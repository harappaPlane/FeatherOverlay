use glam::{Affine3A, Quat, Vec3};

use crate::config::InputConfig;
use crate::types::{ControllerSample, FrameInput, Hand};

use super::AppState;
use super::grab::GrabAnchor;

pub(super) const fn hand_idx(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

pub(super) fn normalized_quat(q: Quat) -> Quat {
    if q.is_finite() && q.length_squared() > 1e-8 {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

pub(super) fn safe_grab_bounds(cfg: &InputConfig) -> (f32, f32) {
    let a = if cfg.grab_min_distance.is_finite() && cfg.grab_min_distance > 0.0 {
        cfg.grab_min_distance
    } else {
        0.3
    };
    let b = if cfg.grab_max_distance.is_finite() && cfg.grab_max_distance > 0.0 {
        cfg.grab_max_distance
    } else {
        5.0
    };
    (a.min(b), a.max(b))
}

pub(super) fn smooth_grab_pose(
    anchor: &mut GrabAnchor,
    target_pose: Affine3A,
    dt_secs: f32,
    cfg: &InputConfig,
) -> Affine3A {
    let s = if cfg.grab_smoothing.is_finite() {
        cfg.grab_smoothing.clamp(0.0, 0.95)
    } else {
        0.0
    };
    if s <= 1e-5 || !dt_secs.is_finite() || !anchor.smoothed_pose.is_finite() {
        anchor.smoothed_pose = target_pose;
        return target_pose;
    }
    if dt_secs <= 0.0 {
        return anchor.smoothed_pose;
    }
    let alpha = (1.0 - s.powf(dt_secs * 90.0)).clamp(0.0, 1.0);
    let prev_pos = Vec3::from(anchor.smoothed_pose.translation);
    let target_pos = Vec3::from(target_pose.translation);
    let prev_rot = normalized_quat(Quat::from_affine3(&anchor.smoothed_pose));
    let target_rot = normalized_quat(Quat::from_affine3(&target_pose));
    let target_rot = if prev_rot.dot(target_rot) < 0.0 {
        -target_rot
    } else {
        target_rot
    };
    let next_pos = prev_pos.lerp(target_pos, alpha);
    let next_rot = prev_rot.slerp(target_rot, alpha).normalize();
    let smoothed = Affine3A::from_rotation_translation(next_rot, next_pos);
    if smoothed.is_finite() {
        anchor.smoothed_pose = smoothed;
        smoothed
    } else {
        anchor.smoothed_pose = target_pose;
        target_pose
    }
}

fn next_trigger_down(prev: bool, ctrl: &ControllerSample, ic: &InputConfig) -> bool {
    if !ctrl.valid
        || !ctrl.trigger_value.is_finite()
        || ctrl.trigger_value <= ic.trigger_release_threshold
    {
        false
    } else if ctrl.trigger_value >= ic.trigger_press_threshold {
        true
    } else {
        prev
    }
}

impl AppState {
    pub(super) fn compute_trigger_edges(&self, input: &FrameInput) -> ([bool; 2], [bool; 2]) {
        let ic = &self.config.input;
        let p = self.prev_trigger_down;
        let cur = [
            next_trigger_down(p[0], &input.left, ic),
            next_trigger_down(p[1], &input.right, ic),
        ];
        (cur, [!p[0] && cur[0], !p[1] && cur[1]])
    }
}
