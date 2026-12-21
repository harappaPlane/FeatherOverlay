use glam::{Affine3A, Mat3, Quat, Vec3};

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
