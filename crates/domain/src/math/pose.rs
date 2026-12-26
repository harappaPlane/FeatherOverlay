use glam::{Affine3A, Mat3, Quat, Vec3};

/// Extracts a sanitized unit up-vector (`+Y` column) from the HMD pose.
///
/// Falls back to world `Vec3::Y` when the matrix is non-finite/singular or the
/// extracted column is degenerate.
#[must_use]
pub fn hmd_up_vector(hmd_pose: Affine3A) -> Vec3 {
    if !hmd_pose.matrix3.is_finite() || hmd_pose.matrix3.determinant().abs() < 1e-6 {
        return Vec3::Y;
    }
    let raw_up = Vec3::from(hmd_pose.matrix3.y_axis);
    if !raw_up.is_finite() || raw_up.length_squared() <= 1e-6 {
        Vec3::Y
    } else {
        raw_up.normalize()
    }
}

/// Computes a world-space rotation whose front normal (`+Z`) faces `hmd_pos`
/// from `overlay_pos` while aligning its up-axis with `up_hint` (HMD up vector).
///
/// Falls back to `fallback_rot` (normalized, or `Quat::IDENTITY` if non-finite/zero)
/// when inputs are non-finite, `overlay_pos` is nearly coincident with `hmd_pos`,
/// or the direction is within the near-zenith/near-nadir pole cone (~5 deg).
#[must_use]
pub fn facing_hmd_rotation_with_up(
    overlay_pos: Vec3,
    hmd_pos: Vec3,
    up_hint: Vec3,
    fallback_rot: Quat,
) -> Quat {
    let fallback = if fallback_rot.is_finite() && fallback_rot.length_squared() > 1e-8 {
        fallback_rot.normalize()
    } else {
        Quat::IDENTITY
    };
    if !overlay_pos.is_finite() || !hmd_pos.is_finite() {
        return fallback;
    }
    let to_hmd = hmd_pos - overlay_pos;
    if !to_hmd.is_finite() || to_hmd.length_squared() < 1e-6 {
        return fallback;
    }
    let up = if up_hint.is_finite() && up_hint.length_squared() > 1e-6 {
        up_hint.normalize()
    } else {
        Vec3::Y
    };
    let z_axis = to_hmd.normalize();
    let raw_x = up.cross(z_axis);
    const POLE_SIN_SQ: f32 = 0.0076;
    if !raw_x.is_finite() || raw_x.length_squared() < POLE_SIN_SQ {
        return fallback;
    }
    let x_axis = raw_x.normalize();
    let y_axis = z_axis.cross(x_axis).normalize();
    let q = Quat::from_mat3(&Mat3::from_cols(x_axis, y_axis, z_axis));
    if q.is_finite() && q.length_squared() > 1e-8 {
        q.normalize()
    } else {
        fallback
    }
}

/// Computes a world-up (`Vec3::Y`) aligned facing rotation; see [`facing_hmd_rotation_with_up`].
#[must_use]
pub fn facing_hmd_rotation(overlay_pos: Vec3, hmd_pos: Vec3, fallback_rot: Quat) -> Quat {
    facing_hmd_rotation_with_up(overlay_pos, hmd_pos, Vec3::Y, fallback_rot)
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
    keyboard_relative_pose_for_aspect(
        desktop_pose,
        desktop_height_m,
        keyboard_width_m,
        crate::keyboard_layout::KEYBOARD_ASPECT_RATIO,
        tilt_degrees,
    )
}

/// Computes the keyboard pose accounting for both physical width and preset aspect ratio.
#[must_use]
pub fn keyboard_relative_pose_for_aspect(
    desktop_pose: Affine3A,
    desktop_height_m: f32,
    keyboard_width_m: f32,
    aspect_ratio: f32,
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
        0.8
    };
    let aspect = if aspect_ratio.is_finite() && aspect_ratio > 0.1 {
        aspect_ratio
    } else {
        crate::keyboard_layout::KEYBOARD_ASPECT_RATIO
    };
    let kb_h = kb_w / aspect;
    let drop_m = (kb_h * 0.5 * tilt.to_radians().cos() + 0.12).max(0.24);
    let local_offset = Vec3::new(0.0, -(h * 0.5) - drop_m, 0.06);
    let local_rot = Quat::from_rotation_x(-tilt.to_radians());
    desktop_pose * Affine3A::from_rotation_translation(local_rot, local_offset)
}
