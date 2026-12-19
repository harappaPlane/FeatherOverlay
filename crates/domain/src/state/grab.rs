use glam::{Affine3A, Quat, Vec3};

use crate::commands::{AppCommand, CommandBuffer};
use crate::config::InputConfig;
use crate::types::{ControllerSample, DEFAULT_OVERLAY_DISTANCE, FrameInput, Hand, OverlayId};

use super::{AppState, InteractionMode};

/// Active grab relative-transform state (prevents start-of-grab distance warp).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrabAnchor {
    pub target: OverlayId,
    pub local_dir: Vec3,
    pub local_rot: Quat,
    pub current_dist: f32,
}

fn safe_grab_bounds(cfg: &InputConfig) -> (f32, f32) {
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

/// Captures the overlay's pose relative to the grabbing controller without snapping distance.
#[must_use]
pub fn begin_grab(
    ctrl_pose: Affine3A,
    overlay_pose: Affine3A,
    target: OverlayId,
    cfg: &InputConfig,
) -> GrabAnchor {
    let (min_d, max_d) = safe_grab_bounds(cfg);
    let fallback = GrabAnchor {
        target,
        local_dir: Vec3::NEG_Z,
        local_rot: Quat::IDENTITY,
        current_dist: DEFAULT_OVERLAY_DISTANCE.clamp(min_d, max_d),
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
        raw_len.max(0.1)
    } else {
        DEFAULT_OVERLAY_DISTANCE
    };
    let current_dist = base_dist.clamp(min_d, max_d);
    let raw_rot = Quat::from_affine3(&rel);
    let local_rot = if raw_rot.is_finite() && raw_rot.length_squared() > 1e-8 {
        raw_rot.normalize()
    } else {
        Quat::IDENTITY
    };
    GrabAnchor {
        target,
        local_dir,
        local_rot,
        current_dist,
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
    let (min_d, max_d) = safe_grab_bounds(cfg);
    if !anchor.current_dist.is_finite() {
        anchor.current_dist = DEFAULT_OVERLAY_DISTANCE.clamp(min_d, max_d);
    }
    if dt_secs.is_finite()
        && dt_secs > 0.0
        && ctrl.stick.y.is_finite()
        && cfg.stick_deadzone.is_finite()
        && cfg.grab_depth_speed.is_finite()
        && ctrl.stick.y.abs() > cfg.stick_deadzone
    {
        let next = anchor.current_dist + ctrl.stick.y * cfg.grab_depth_speed * dt_secs;
        if next.is_finite() {
            anchor.current_dist = next.clamp(min_d, max_d);
        }
    } else {
        anchor.current_dist = anchor.current_dist.clamp(min_d, max_d);
    }
    let local_dir = if anchor.local_dir.is_finite() && anchor.local_dir.length_squared() > 1e-8 {
        anchor.local_dir.normalize()
    } else {
        Vec3::NEG_Z
    };
    let local_rot = if anchor.local_rot.is_finite() && anchor.local_rot.length_squared() > 1e-8 {
        anchor.local_rot.normalize()
    } else {
        Quat::IDENTITY
    };
    let rel = Affine3A::from_rotation_translation(local_rot, local_dir * anchor.current_dist);
    if !ctrl.pose.is_finite() || ctrl.pose.matrix3.determinant().abs() < 1e-6 {
        return rel;
    }
    let world = ctrl.pose * rel;
    if world.is_finite() { world } else { rel }
}

impl AppState {
    pub(super) fn start_grab(&mut self, hand: Hand, target: OverlayId, ctrl: &ControllerSample) {
        self.pointer.scroll_accum = 0.0;
        let pose = match target {
            OverlayId::Keyboard => self.keyboard_pose,
            _ => self.desktop_pose,
        };
        let a = begin_grab(ctrl.pose, pose, target, &self.config.input);
        self.mode = InteractionMode::Grabbing {
            hand,
            target: a.target,
            local_dir: a.local_dir,
            local_rot: a.local_rot,
            current_dist: a.current_dist,
        };
    }

    pub(super) fn step_active_grab(&mut self, input: &FrameInput, out: &mut CommandBuffer) {
        let InteractionMode::Grabbing {
            hand,
            target,
            local_dir,
            local_rot,
            current_dist,
        } = self.mode
        else {
            return;
        };
        let ctrl = *self.controller(input, hand);
        if !ctrl.valid
            || !ctrl.grab_pressed
            || !self.desktop_visible
            || (target == OverlayId::Keyboard && !self.keyboard_visible)
        {
            self.mode = if self.desktop_visible {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            return;
        }
        if !ctrl.pose.is_finite() || ctrl.pose.matrix3.determinant().abs() < 1e-6 {
            return;
        }
        let mut anchor = GrabAnchor {
            target,
            local_dir,
            local_rot,
            current_dist,
        };
        let new_pose = step_grab(&mut anchor, &ctrl, input.dt_secs, &self.config.input);
        self.mode = InteractionMode::Grabbing {
            hand,
            target,
            local_dir: anchor.local_dir,
            local_rot: anchor.local_rot,
            current_dist: anchor.current_dist,
        };
        match target {
            OverlayId::Keyboard => self.keyboard_pose = new_pose,
            _ => {
                self.desktop_pose = new_pose;
                self.sync_keyboard_pose(out);
                self.sync_desktop_bar_pose(out);
            }
        }
        out.push(AppCommand::SetOverlayTransform {
            target,
            transform: new_pose,
        });
    }
}
