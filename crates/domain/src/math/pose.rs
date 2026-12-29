use glam::{Affine3A, Mat3, Quat, Vec3};

fn try_normalize_gt(v: Vec3, min_sq: f32) -> Option<Vec3> {
    let sq = v.length_squared();
    if v.is_finite() && sq.is_finite() && sq > min_sq {
        Some(v / sq.sqrt())
    } else {
        None
    }
}

/// Extracts a sanitized unit up-vector (`+Y` column) from the HMD pose.
///
/// Returns `None` when the matrix is non-finite, singular, mirrored, or the
/// extracted column is degenerate or overflows.
pub(crate) fn try_hmd_up_vector(hmd_pose: Affine3A) -> Option<Vec3> {
    let det = hmd_pose.matrix3.determinant();
    if !hmd_pose.matrix3.is_finite() || !det.is_finite() || det <= 1e-6 {
        return None;
    }
    try_normalize_gt(Vec3::from(hmd_pose.matrix3.y_axis), 1e-6)
}

/// Extracts a sanitized unit up-vector (`+Y` column) from the HMD pose.
///
/// Falls back to world `Vec3::Y` when the matrix is non-finite, singular,
/// mirrored, or the extracted column is degenerate or overflowing.
#[must_use]
pub fn hmd_up_vector(hmd_pose: Affine3A) -> Vec3 {
    try_hmd_up_vector(hmd_pose).unwrap_or(Vec3::Y)
}

/// Computes a world-space rotation whose front normal (`+Z`) faces `hmd_pos`
/// from `overlay_pos` while aligning its up-axis with `up_hint` (HMD up vector).
///
/// Falls back to `fallback_rot` (normalized, or `Quat::IDENTITY` if non-finite/zero)
/// when inputs are non-finite, `overlay_pos` is nearly coincident with `hmd_pos`,
/// or the direction is within the near-pole cone (~5 deg) relative to `up_hint`.
#[must_use]
pub fn facing_hmd_rotation_with_up(
    overlay_pos: Vec3,
    hmd_pos: Vec3,
    up_hint: Vec3,
    fallback_rot: Quat,
) -> Quat {
    let fsq = fallback_rot.length_squared();
    let fallback = if fallback_rot.is_finite() && fsq.is_finite() && fsq > 1e-8 {
        fallback_rot.normalize()
    } else {
        Quat::IDENTITY
    };
    if !overlay_pos.is_finite() || !hmd_pos.is_finite() {
        return fallback;
    }
    let to_hmd = hmd_pos - overlay_pos;
    let dsq = to_hmd.length_squared();
    if !to_hmd.is_finite() || !dsq.is_finite() || dsq < 1e-6 {
        return fallback;
    }
    let usq = up_hint.length_squared();
    let up = if up_hint.is_finite() && usq.is_finite() && usq > 1e-6 {
        up_hint / usq.sqrt()
    } else {
        Vec3::Y
    };
    let z_axis = to_hmd / dsq.sqrt();
    let raw_x = up.cross(z_axis);
    const POLE_SIN_SQ: f32 = 0.0076;
    let xsq = raw_x.length_squared();
    if !raw_x.is_finite() || !xsq.is_finite() || xsq < POLE_SIN_SQ {
        return fallback;
    }
    let x_axis = raw_x / xsq.sqrt();
    let raw_y = z_axis.cross(x_axis);
    let ysq = raw_y.length_squared();
    if !raw_y.is_finite() || !ysq.is_finite() || ysq <= 1e-8 {
        return fallback;
    }
    let y_axis = raw_y / ysq.sqrt();
    let q = Quat::from_mat3(&Mat3::from_cols(x_axis, y_axis, z_axis));
    let qsq = q.length_squared();
    if q.is_finite() && qsq.is_finite() && qsq > 1e-8 {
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

/// Extracts a right-handed orthonormal `(fwd, up, right)` basis from the HMD pose.
///
/// Returns `None` when the matrix is non-finite, singular, mirrored, or the
/// extracted axes are degenerate.
fn hmd_basis(hmd_pose: Affine3A) -> Option<(Vec3, Vec3, Vec3)> {
    let det = hmd_pose.matrix3.determinant();
    if !hmd_pose.matrix3.is_finite() || !det.is_finite() || det <= 1e-6 {
        return None;
    }
    let fwd = try_normalize_gt(hmd_pose.transform_vector3(Vec3::NEG_Z), 1e-6)?;
    let raw_up = try_normalize_gt(Vec3::from(hmd_pose.matrix3.y_axis), 1e-6)?;
    let right = try_normalize_gt(fwd.cross(raw_up), 1e-6)?;
    let up = try_normalize_gt(right.cross(fwd), 1e-6)?;
    Some((fwd, up, right))
}

/// Places an overlay `distance_meters` in front of the HMD's gaze.
///
/// For level or upward gaze (`fwd.y >= 0`), the overlay faces the HMD with the
/// HMD's pitch and roll fully preserved. For downward gaze (`fwd.y < 0`), the
/// forward direction is clamped to horizontal (`0°` pitch) while HMD roll is
/// preserved continuously across the `pitch = 0°` boundary.
#[must_use]
pub fn hmd_front_pose(hmd_pose: Affine3A, distance_meters: f32) -> Affine3A {
    let dist = if distance_meters.is_finite() {
        distance_meters.max(0.2)
    } else {
        1.5
    };
    let raw_pos = Vec3::from(hmd_pose.translation);
    let hmd_pos = if raw_pos.is_finite() {
        raw_pos
    } else {
        Vec3::ZERO
    };
    let (fwd, up, right) = hmd_basis(hmd_pose).unwrap_or((Vec3::NEG_Z, Vec3::Y, Vec3::X));
    let (target_fwd, x_axis, y_axis) = if fwd.y >= 0.0 {
        (fwd, right, up)
    } else {
        let horiz = Vec3::new(fwd.x, 0.0, fwd.z);
        let target_fwd = if let Some(f) = try_normalize_gt(horiz, 1e-6) {
            f
        } else {
            let projected = Vec3::new(up.x, 0.0, up.z);
            try_normalize_gt(projected, 1e-6).unwrap_or(Vec3::NEG_Z)
        };
        let lift = Quat::from_rotation_arc(fwd, target_fwd);
        let lifted_up = lift * up;
        let z_axis = -target_fwd;
        let x_axis = try_normalize_gt(lifted_up.cross(z_axis), 1e-6)
            .unwrap_or_else(|| Vec3::Y.cross(z_axis).normalize());
        let y_axis = z_axis.cross(x_axis).normalize();
        (target_fwd, x_axis, y_axis)
    };
    Affine3A::from_mat3_translation(
        Mat3::from_cols(x_axis, y_axis, -target_fwd),
        hmd_pos + target_fwd * dist,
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
