mod pose;
mod ray;

pub(crate) use pose::try_hmd_up_vector;
pub use pose::{
    facing_hmd_rotation, facing_hmd_rotation_with_up, hmd_front_pose, hmd_up_vector,
    keyboard_relative_pose, keyboard_relative_pose_for_aspect, keyboard_relative_pose_for_width,
};
pub use ray::{
    RayHit, compute_laser_visual, controller_ray, laser_billboard_pose, laser_uv_v_max,
    ray_intersect_overlay, ray_intersect_plane,
};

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
