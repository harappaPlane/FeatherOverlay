use glam::{Affine3A, Mat3, Vec2, Vec3};

use crate::types::{LaserVisual, MAX_RAY_LENGTH};

/// Result of a successful ray-plane intersection against an overlay quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    pub distance: f32,
    pub uv: Vec2,
    pub world_point: Vec3,
    pub world_normal: Vec3,
}

/// Extracts world-space ray origin and forward direction (`-Z`) from a controller pose.
#[must_use]
pub fn controller_ray(pose: Affine3A) -> (Vec3, Vec3) {
    let origin = Vec3::from(pose.translation);
    let dir = pose.transform_vector3(Vec3::NEG_Z).normalize_or_zero();
    (origin, dir)
}

/// Intersects a world-space ray with an overlay's local XY plane (`z = 0`).
/// UVs follow D3D11 top-left origin; returns `None` for back/parallel/out-of-range hits.
#[must_use]
pub fn ray_intersect_overlay(
    ray_origin: Vec3,
    ray_dir: Vec3,
    overlay_transform: Affine3A,
    width_meters: f32,
    height_meters: f32,
) -> Option<RayHit> {
    if !ray_origin.is_finite()
        || !ray_dir.is_finite()
        || !overlay_transform.is_finite()
        || !width_meters.is_finite()
        || !height_meters.is_finite()
        || width_meters <= 0.0
        || height_meters <= 0.0
    {
        return None;
    }

    let dir_len = ray_dir.length();
    if !dir_len.is_finite() || dir_len < 1e-6 {
        return None;
    }
    let dir = ray_dir / dir_len;

    if overlay_transform.matrix3.determinant().abs() < 1e-6 {
        return None;
    }
    let inv = overlay_transform.inverse();
    let local_origin = inv.transform_point3(ray_origin);
    let local_dir = inv.transform_vector3(dir);

    if !local_dir.z.is_finite() || local_dir.z >= -1e-6 {
        return None;
    }

    let t = -local_origin.z / local_dir.z;
    if !t.is_finite() || t <= 0.0 || t > MAX_RAY_LENGTH {
        return None;
    }

    let local_hit = local_origin + local_dir * t;
    let u = (local_hit.x / width_meters) + 0.5;
    let v = 0.5 - (local_hit.y / height_meters);
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return None;
    }

    let world_normal = overlay_transform
        .transform_vector3(Vec3::Z)
        .normalize_or(Vec3::Z);
    Some(RayHit {
        distance: t,
        uv: Vec2::new(u, v),
        world_point: ray_origin + dir * t,
        world_normal,
    })
}

/// Intersects a world-space ray with an overlay's local XY plane (`z = 0`) without
/// clamping the hit to the overlay bounds.
#[must_use]
pub fn ray_intersect_plane(
    ray_origin: Vec3,
    ray_dir: Vec3,
    plane_transform: Affine3A,
) -> Option<(f32, Vec2, Vec3, Vec3)> {
    if !ray_origin.is_finite() || !ray_dir.is_finite() || !plane_transform.is_finite() {
        return None;
    }
    let dir_len = ray_dir.length();
    if !dir_len.is_finite() || dir_len < 1e-6 {
        return None;
    }
    let dir = ray_dir / dir_len;
    if plane_transform.matrix3.determinant().abs() < 1e-6 {
        return None;
    }
    let inv = plane_transform.inverse();
    let local_origin = inv.transform_point3(ray_origin);
    let local_dir = inv.transform_vector3(dir);
    if !local_dir.z.is_finite() || local_dir.z >= -1e-6 {
        return None;
    }
    let t = -local_origin.z / local_dir.z;
    if !t.is_finite() || t <= 0.0 || t > MAX_RAY_LENGTH {
        return None;
    }
    let local_hit = local_origin + local_dir * t;
    let local_xy_m = Vec2::new(local_hit.x, local_hit.y);
    let world_normal = plane_transform
        .transform_vector3(Vec3::Z)
        .normalize_or(Vec3::Z);
    Some((t, local_xy_m, ray_origin + dir * t, world_normal))
}

/// Computes the laser quad's `v_max` UV crop (`L / MAX_RAY_LENGTH`), clamped to `[0.0, 1.0]`.
#[must_use]
pub fn laser_uv_v_max(hit_distance: f32) -> f32 {
    if !hit_distance.is_finite() || hit_distance <= 0.0 {
        return 0.0;
    }
    (hit_distance / MAX_RAY_LENGTH).clamp(0.0, 1.0)
}

/// Computes a rigid billboard pose for a `MAX_RAY_LENGTH` laser quad along `ray_dir`.
#[must_use]
pub fn laser_billboard_pose(ray_origin: Vec3, ray_dir: Vec3, hmd_pos: Vec3) -> Affine3A {
    let dir = if ray_dir.is_finite() && ray_dir.length_squared() > 1e-8 {
        ray_dir.normalize()
    } else {
        Vec3::NEG_Z
    };

    let y_axis = -dir;
    let to_hmd = if hmd_pos.is_finite() && ray_origin.is_finite() {
        hmd_pos - ray_origin
    } else {
        Vec3::Y
    };
    let mut z_raw = to_hmd - y_axis * to_hmd.dot(y_axis);
    if z_raw.length_squared() < 1e-6 {
        let fallback = if y_axis.y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        };
        z_raw = fallback - y_axis * fallback.dot(y_axis);
    }
    let z_axis = z_raw.normalize();
    let x_axis = y_axis.cross(z_axis).normalize();

    let origin = if ray_origin.is_finite() {
        ray_origin
    } else {
        Vec3::ZERO
    };
    let center = origin + dir * (MAX_RAY_LENGTH * 0.5);
    Affine3A::from_mat3_translation(Mat3::from_cols(x_axis, y_axis, z_axis), center)
}

/// Builds a [`LaserVisual`] from ray origin/direction, HMD position, and optional hit result.
#[must_use]
pub fn compute_laser_visual(
    ray_origin: Vec3,
    ray_dir: Vec3,
    hmd_pos: Vec3,
    hit: Option<RayHit>,
) -> LaserVisual {
    let Some(h) = hit else {
        return LaserVisual::default();
    };
    LaserVisual {
        visible: true,
        transform: laser_billboard_pose(ray_origin, ray_dir, hmd_pos),
        v_max: laser_uv_v_max(h.distance),
        hit_point: Some(h.world_point),
        hit_normal: Some(h.world_normal),
        hit_distance: h.distance,
    }
}
