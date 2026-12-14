use glam::{Affine3A, Quat, Vec3};

use crate::commands::{AppCommand, CommandBuffer};
use crate::config::InputConfig;
use crate::types::{ControllerSample, FrameInput, Hand, OverlayId};

use super::{AppState, InteractionMode};

/// Active grab relative-transform state (prevents start-of-grab distance warp).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrabAnchor {
    pub target: OverlayId,
    pub local_dir: Vec3,
    pub local_rot: Quat,
    pub current_dist: f32,
}

/// Captures the overlay's pose relative to the grabbing controller without snapping distance.
#[must_use]
pub fn begin_grab(
    ctrl_pose: Affine3A,
    overlay_pose: Affine3A,
    target: OverlayId,
    cfg: &InputConfig,
) -> GrabAnchor {
    let rel = ctrl_pose.inverse() * overlay_pose;
    let trans = Vec3::from(rel.translation);
    let raw_len = trans.length();
    let local_dir = if raw_len > 1e-4 {
        trans / raw_len
    } else {
        Vec3::NEG_Z
    };
    let base_dist = raw_len.max(0.1);
    let current_dist = base_dist.clamp(cfg.grab_min_distance, cfg.grab_max_distance);
    let local_rot = Quat::from_affine3(&rel).normalize();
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
    if dt_secs.is_finite()
        && dt_secs > 0.0
        && ctrl.stick.y.is_finite()
        && ctrl.stick.y.abs() > cfg.stick_deadzone
    {
        anchor.current_dist = (anchor.current_dist + ctrl.stick.y * cfg.grab_depth_speed * dt_secs)
            .clamp(cfg.grab_min_distance, cfg.grab_max_distance);
    }
    let rel = Affine3A::from_rotation_translation(
        anchor.local_rot,
        anchor.local_dir * anchor.current_dist,
    );
    ctrl.pose * rel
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
            }
        }
        out.push(AppCommand::SetOverlayTransform {
            target,
            transform: new_pose,
        });
    }
}
