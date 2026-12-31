use glam::{Affine3A, Quat, Vec3};

use crate::config::InputConfig;
use crate::types::{ControllerSample, DEFAULT_OVERLAY_DISTANCE, OverlayId};

use super::grab_smooth::{
    normalized_quat, safe_grab_bounds, smooth_grab_facing_pose, smooth_grab_pose,
};

/// Active grab relative-transform state (prevents start-of-grab distance warp).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrabAnchor {
    pub target: OverlayId,
    pub local_dir: Vec3,
    pub local_rot: Quat,
    pub current_dist: f32,
    pub smoothed_pose: Affine3A,
}

/// Captures the overlay's pose relative to the grabbing controller without snapping distance.
#[must_use]
pub fn begin_grab(
    ctrl_pose: Affine3A,
    overlay_pose: Affine3A,
    target: OverlayId,
    cfg: &InputConfig,
) -> GrabAnchor {
    let (min_d, max_d) = safe_grab_bounds(cfg);
    let smoothed_pose = if overlay_pose.is_finite() {
        overlay_pose
    } else {
        Affine3A::IDENTITY
    };
    let fallback = GrabAnchor {
        target,
        local_dir: Vec3::NEG_Z,
        local_rot: Quat::IDENTITY,
        current_dist: DEFAULT_OVERLAY_DISTANCE.clamp(min_d, max_d),
        smoothed_pose,
    };
    if !ctrl_pose.is_finite()
        || !overlay_pose.is_finite()
        || ctrl_pose.matrix3.determinant().abs() < 1e-6
    {
        return fallback;
    }
    let rel = ctrl_pose.inverse() * overlay_pose;
    if !rel.is_finite() {
        return fallback;
    }
    let trans = Vec3::from(rel.translation);
    let raw_len = trans.length();
    let local_dir = if raw_len.is_finite() && raw_len > 1e-4 {
        trans / raw_len
    } else {
        Vec3::NEG_Z
    };
    let base_dist = if raw_len.is_finite() {
        raw_len.max(min_d)
    } else {
        DEFAULT_OVERLAY_DISTANCE
    };
    let current_dist = base_dist.clamp(min_d, max_d);
    let local_rot = normalized_quat(Quat::from_affine3(&rel));
    GrabAnchor {
        target,
        local_dir,
        local_rot,
        current_dist,
        smoothed_pose,
    }
}

fn update_grab_dist(anchor: &mut GrabAnchor, ctrl: &ControllerSample, dt: f32, cfg: &InputConfig) {
    let (min_d, max_d) = safe_grab_bounds(cfg);
    if !anchor.current_dist.is_finite() {
        anchor.current_dist = DEFAULT_OVERLAY_DISTANCE.clamp(min_d, max_d);
    }
    if dt.is_finite()
        && dt > 0.0
        && ctrl.stick.y.is_finite()
        && cfg.stick_deadzone.is_finite()
        && cfg.grab_depth_speed.is_finite()
        && ctrl.stick.y.abs() > cfg.stick_deadzone
    {
        let next = anchor.current_dist + ctrl.stick.y * cfg.grab_depth_speed * dt;
        if next.is_finite() {
            anchor.current_dist = next.clamp(min_d, max_d);
        }
    } else {
        anchor.current_dist = anchor.current_dist.clamp(min_d, max_d);
    }
}

fn grab_target_pose(anchor: &GrabAnchor, ctrl: &ControllerSample) -> Affine3A {
    let local_dir = if anchor.local_dir.is_finite() && anchor.local_dir.length_squared() > 1e-8 {
        anchor.local_dir.normalize()
    } else {
        Vec3::NEG_Z
    };
    let local_rot = normalized_quat(anchor.local_rot);
    let rel = Affine3A::from_rotation_translation(local_rot, local_dir * anchor.current_dist);
    if !ctrl.pose.is_finite() || ctrl.pose.matrix3.determinant().abs() < 1e-6 {
        rel
    } else {
        let world = ctrl.pose * rel;
        if world.is_finite() { world } else { rel }
    }
}

/// Updates grab depth from `stick.y` and returns the new world-space overlay transform.
#[must_use]
pub fn step_grab(
    anchor: &mut GrabAnchor,
    ctrl: &ControllerSample,
    dt_secs: f32,
    cfg: &InputConfig,
) -> Affine3A {
    update_grab_dist(anchor, ctrl, dt_secs, cfg);
    let target_pose = grab_target_pose(anchor, ctrl);
    smooth_grab_pose(anchor, target_pose, dt_secs, cfg)
}

/// Like `step_grab`, but orients the overlay's front face toward the HMD position
/// with its up-axis aligned to the HMD's up vector (roll follows HMD tilt).
#[must_use]
pub fn step_grab_facing_hmd(
    anchor: &mut GrabAnchor,
    ctrl: &ControllerSample,
    hmd_pose: Affine3A,
    dt_secs: f32,
    cfg: &InputConfig,
) -> Affine3A {
    update_grab_dist(anchor, ctrl, dt_secs, cfg);
    let target = grab_target_pose(anchor, ctrl);
    let target_pos = Vec3::from(target.translation);
    smooth_grab_facing_pose(anchor, target_pos, hmd_pose, dt_secs, cfg)
}
