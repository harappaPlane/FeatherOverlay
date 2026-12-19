use glam::{Affine3A, Mat3, Quat, Vec2, Vec3};

use crate::types::{LaserVisual, MAX_RAY_LENGTH};

/// Result of a successful ray-plane intersection against an overlay quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    pub distance: f32,
    pub uv: Vec2,
    pub world_point: Vec3,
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

    Some(RayHit {
        distance: t,
        uv: Vec2::new(u, v),
        world_point: ray_origin + dir * t,
    })
}
/// Converts a constant diagonal size in meters and pixel resolution into `(width_m, height_m)`.
#[must_use]
pub fn size_from_diagonal(
    diagonal_meters: f32,
    pixel_width: u32,
    pixel_height: u32,
) -> Option<(f32, f32)> {
    if !diagonal_meters.is_finite()
        || diagonal_meters <= 0.0
        || pixel_width == 0
        || pixel_height == 0
    {
        return None;
    }
    let w = pixel_width as f64;
    let h = pixel_height as f64;
    let diag = (w * w + h * h).sqrt();
    Some((
        (diagonal_meters as f64 * (w / diag)) as f32,
        (diagonal_meters as f64 * (h / diag)) as f32,
    ))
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
        hit_distance: h.distance,
    }
}
/// Places an upright overlay `distance_meters` directly in front of the HMD's horizontal gaze.
#[must_use]
pub fn hmd_front_pose(hmd_pose: Affine3A, distance_meters: f32) -> Affine3A {
    let raw_pos = Vec3::from(hmd_pose.translation);
    let hmd_pos = if raw_pos.is_finite() {
        raw_pos
    } else {
        Vec3::ZERO
    };
    let raw_fwd = if hmd_pose.matrix3.is_finite() {
        hmd_pose.transform_vector3(Vec3::NEG_Z)
    } else {
        Vec3::NEG_Z
    };
    let horiz = Vec3::new(raw_fwd.x, 0.0, raw_fwd.z);
    let fwd = if horiz.is_finite() && horiz.length_squared() > 1e-6 {
        horiz.normalize()
    } else {
        let axis = if raw_fwd.y < 0.0 {
            Vec3::Y
        } else {
            Vec3::NEG_Y
        };
        let projected = if hmd_pose.matrix3.is_finite() {
            let v = hmd_pose.transform_vector3(axis);
            Vec3::new(v.x, 0.0, v.z)
        } else {
            Vec3::ZERO
        };
        if projected.is_finite() && projected.length_squared() > 1e-6 {
            projected.normalize()
        } else {
            Vec3::NEG_Z
        }
    };
    let z_axis = -fwd;
    let x_axis = Vec3::Y.cross(z_axis).normalize();
    let dist = if distance_meters.is_finite() {
        distance_meters.max(0.2)
    } else {
        1.5
    };
    Affine3A::from_mat3_translation(
        Mat3::from_cols(x_axis, Vec3::Y, z_axis),
        hmd_pos + fwd * dist,
    )
}
/// Computes the keyboard overlay's world pose directly beneath the desktop overlay.
#[must_use]
pub fn keyboard_relative_pose(
    desktop_pose: Affine3A,
    desktop_height_m: f32,
    tilt_degrees: f32,
) -> Affine3A {
    keyboard_relative_pose_for_width(desktop_pose, desktop_height_m, 0.7, tilt_degrees)
}

/// Computes the keyboard pose accounting for keyboard width so tall keyboards don't overlap.
#[must_use]
pub fn keyboard_relative_pose_for_width(
    desktop_pose: Affine3A,
    desktop_height_m: f32,
    keyboard_width_m: f32,
    tilt_degrees: f32,
) -> Affine3A {
    let h = if desktop_height_m.is_finite() && desktop_height_m > 0.0 {
        desktop_height_m
    } else {
        0.7
    };
    let tilt = if tilt_degrees.is_finite() {
        tilt_degrees
    } else {
        25.0
    };
    let kb_w = if keyboard_width_m.is_finite() && keyboard_width_m > 0.0 {
        keyboard_width_m
    } else {
        0.7
    };
    let kb_h = kb_w / crate::keyboard_layout::KEYBOARD_ASPECT_RATIO;
    let drop_m = (kb_h * 0.5 * tilt.to_radians().cos() + 0.12).max(0.24);
    let local_offset = Vec3::new(0.0, -(h * 0.5) - drop_m, 0.06);
    let local_rot = Quat::from_rotation_x(-tilt.to_radians());
    desktop_pose * Affine3A::from_rotation_translation(local_rot, local_offset)
}
