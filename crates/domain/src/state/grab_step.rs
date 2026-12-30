use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::types::{ControllerSample, FrameInput, Hand, OverlayId};

use super::grab::{GrabAnchor, begin_grab, step_grab_facing_hmd};
use super::grab_scale::pose_usable;
use super::helpers::hand_idx;
use super::{AppState, InteractionMode};

impl AppState {
    pub(super) fn start_grab(
        &mut self,
        hand: Hand,
        target: OverlayId,
        ctrl: &ControllerSample,
        out: &mut CommandBuffer,
    ) {
        self.keyboard
            .release_held_keys_and_hover(self.config.keyboard.layout, out);
        self.pointer.scroll_accum = 0.0;
        let pose = match target {
            OverlayId::Keyboard => self.keyboard_pose,
            OverlayId::Desktop(id) => {
                self.focused_window = Some(id);
                self.window(id).map_or(glam::Affine3A::IDENTITY, |w| w.pose)
            }
            OverlayId::Settings => self.settings.pose,
            _ => glam::Affine3A::IDENTITY,
        };
        let a = begin_grab(ctrl.pose, pose, target, &self.config.input);
        self.grab_scale_rearm = ctrl.trigger_value.is_finite()
            && ctrl.trigger_value > self.config.input.trigger_release_threshold;
        self.mode = InteractionMode::Grabbing {
            hand,
            target: a.target,
            local_dir: a.local_dir,
            local_rot: a.local_rot,
            current_dist: a.current_dist,
            smoothed_pose: a.smoothed_pose,
            scale: None,
        };
    }

    pub(super) fn step_active_grab(
        &mut self,
        input: &FrameInput,
        cur_trigger_down: [bool; 2],
        out: &mut CommandBuffer,
    ) {
        let InteractionMode::Grabbing {
            hand,
            target,
            local_dir,
            local_rot,
            current_dist,
            smoothed_pose,
            scale,
        } = self.mode
        else {
            return;
        };
        let ctrl = *self.controller(input, hand);
        let mut anchor = GrabAnchor {
            target,
            local_dir,
            local_rot,
            current_dist,
            smoothed_pose,
        };
        if target == OverlayId::Wrist {
            super::wrist_grab::step_active_wrist_grab(
                self,
                input,
                hand,
                anchor,
                scale,
                cur_trigger_down,
                out,
            );
            return;
        }
        let trigger_down = cur_trigger_down[hand_idx(hand)];
        let target_valid = match target {
            OverlayId::Desktop(id) => {
                self.desktop_visible && self.window(id).is_some_and(|w| !w.locked)
            }
            OverlayId::Keyboard => self.is_desktop_visible() && self.keyboard_visible,
            OverlayId::Settings => self.settings.visible,
            _ => false,
        };
        let button_held = if target == OverlayId::Settings {
            ctrl.grab_pressed || trigger_down
        } else {
            ctrl.grab_pressed
        };
        if !ctrl.valid || !ctrl.actions_sampled || !button_held || !target_valid {
            self.grab_scale_rearm = false;
            if target == OverlayId::Keyboard && scale.is_some_and(|s| s.dirty) {
                out.push(AppCommand::SaveConfigAsync);
            }
            self.mode = if self.is_desktop_visible() || self.settings.visible {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            return;
        }
        if self.grab_scale_rearm && !trigger_down {
            self.grab_scale_rearm = false;
        }
        let effective_trigger = trigger_down && !self.grab_scale_rearm;
        if let Some(s) = scale {
            if effective_trigger {
                let updated = self.step_grab_scale_active(hand, target, &ctrl, None, s, out);
                self.mode = InteractionMode::Grabbing {
                    hand,
                    target,
                    local_dir: anchor.local_dir,
                    local_rot: anchor.local_rot,
                    current_dist: anchor.current_dist,
                    smoothed_pose: anchor.smoothed_pose,
                    scale: Some(updated),
                };
                return;
            }
            if target == OverlayId::Keyboard && s.dirty {
                out.push(AppCommand::SaveConfigAsync);
            }
            let overlay_pose = match target {
                OverlayId::Keyboard => Some(self.keyboard_pose),
                OverlayId::Desktop(id) => self.window(id).map(|w| w.pose),
                OverlayId::Settings => Some(self.settings.pose),
                _ => None,
            };
            if pose_usable(ctrl.pose)
                && let Some(op) = overlay_pose
            {
                anchor = begin_grab(ctrl.pose, op, target, &self.config.input);
            }
            self.mode = InteractionMode::Grabbing {
                hand,
                target,
                local_dir: anchor.local_dir,
                local_rot: anchor.local_rot,
                current_dist: anchor.current_dist,
                smoothed_pose: anchor.smoothed_pose,
                scale: None,
            };
            return;
        }
        if effective_trigger {
            if let Some(new_scale) = self.begin_grab_scale(hand, target, &ctrl, None, out) {
                self.mode = InteractionMode::Grabbing {
                    hand,
                    target,
                    local_dir: anchor.local_dir,
                    local_rot: anchor.local_rot,
                    current_dist: anchor.current_dist,
                    smoothed_pose: anchor.smoothed_pose,
                    scale: Some(new_scale),
                };
            }
            return;
        }
        if !pose_usable(ctrl.pose) {
            return;
        }
        let new_pose = step_grab_facing_hmd(
            &mut anchor,
            &ctrl,
            input.hmd_pose,
            input.dt_secs,
            &self.config.input,
        );
        self.mode = InteractionMode::Grabbing {
            hand,
            target,
            local_dir: anchor.local_dir,
            local_rot: anchor.local_rot,
            current_dist: anchor.current_dist,
            smoothed_pose: anchor.smoothed_pose,
            scale: None,
        };
        match target {
            OverlayId::Keyboard => self.keyboard_pose = new_pose,
            OverlayId::Desktop(id) => {
                if let Some(win) = self.window_mut(id) {
                    win.pose = new_pose;
                    win.bar_pose = desktop_bar_relative_pose(new_pose, win.size.1);
                    let bar_pose = win.bar_pose;
                    out.push(AppCommand::SetOverlayTransform {
                        target: OverlayId::DesktopBar(id),
                        transform: bar_pose,
                    });
                }
                if self.focused_window == Some(id) {
                    self.sync_keyboard_pose(out);
                }
            }
            OverlayId::Settings => {
                self.settings.pose = new_pose;
            }
            _ => {}
        }
        out.push(AppCommand::SetOverlayTransform {
            target,
            transform: new_pose,
        });
    }
}
