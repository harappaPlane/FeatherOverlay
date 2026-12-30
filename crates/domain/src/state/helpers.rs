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
    let lsq = q.length_squared();
    if q.is_finite() && lsq.is_finite() && lsq > 1e-8 {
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

pub(super) fn smooth_grab_facing_pose(
    anchor: &mut GrabAnchor,
    target_pos: Vec3,
    hmd_pose: Affine3A,
    dt_secs: f32,
    cfg: &InputConfig,
) -> Affine3A {
    const GRAB_FACING_ROT_TAU_SECS: f32 = 0.05;
    let s = if cfg.grab_smoothing.is_finite() {
        cfg.grab_smoothing.clamp(0.0, 0.95)
    } else {
        0.0
    };
    let was_finite = anchor.smoothed_pose.is_finite();
    let prev_pos = if was_finite {
        Vec3::from(anchor.smoothed_pose.translation)
    } else {
        target_pos
    };
    let prev_rot = if was_finite {
        normalized_quat(Quat::from_affine3(&anchor.smoothed_pose))
    } else {
        Quat::IDENTITY
    };
    if !dt_secs.is_finite() || dt_secs <= 0.0 {
        if was_finite && s > 1e-5 && dt_secs <= 0.0 {
            return anchor.smoothed_pose;
        }
        let next_pos = if s <= 1e-5 || !was_finite {
            target_pos
        } else {
            prev_pos
        };
        let fallback = Affine3A::from_rotation_translation(prev_rot, next_pos);
        let fallback = if fallback.is_finite() {
            fallback
        } else {
            Affine3A::IDENTITY
        };
        anchor.smoothed_pose = fallback;
        return fallback;
    }
    let next_pos = if s <= 1e-5 {
        target_pos
    } else {
        let alpha_pos = (1.0 - s.powf(dt_secs * 90.0)).clamp(0.0, 1.0);
        prev_pos.lerp(target_pos, alpha_pos)
    };
    let hmd_pos = Vec3::from(hmd_pose.translation);
    let hmd_up = crate::math::try_hmd_up_vector(hmd_pose).unwrap_or_else(|| prev_rot * Vec3::Y);
    let target_rot = crate::math::facing_hmd_rotation_with_up(next_pos, hmd_pos, hmd_up, prev_rot);
    let alpha_rot = (1.0 - (-dt_secs / GRAB_FACING_ROT_TAU_SECS).exp()).clamp(0.0, 1.0);
    let target_rot = if prev_rot.dot(target_rot) < 0.0 {
        -target_rot
    } else {
        target_rot
    };
    let next_rot = normalized_quat(prev_rot.slerp(target_rot, alpha_rot));
    let smoothed = Affine3A::from_rotation_translation(next_rot, next_pos);
    if smoothed.is_finite() {
        anchor.smoothed_pose = smoothed;
        smoothed
    } else {
        let fallback = Affine3A::from_rotation_translation(prev_rot, target_pos);
        let fallback = if fallback.is_finite() {
            fallback
        } else {
            Affine3A::IDENTITY
        };
        anchor.smoothed_pose = fallback;
        fallback
    }
}

pub(super) const fn sample_ready(ctrl: &ControllerSample) -> bool {
    ctrl.valid && ctrl.actions_sampled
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
        let mut down = [false; 2];
        let mut rising = [false; 2];
        for (idx, ctrl) in [&input.left, &input.right].into_iter().enumerate() {
            if !sample_ready(ctrl) {
                continue;
            }
            if self.prev_actions_sampled[idx] && !self.trigger_rearm[idx] {
                down[idx] = next_trigger_down(self.prev_trigger_down[idx], ctrl, ic);
                rising[idx] = !self.prev_trigger_down[idx] && down[idx];
            } else {
                down[idx] = ctrl.trigger_value.is_finite()
                    && ctrl.trigger_value > ic.trigger_release_threshold;
            }
        }
        (down, rising)
    }
}
