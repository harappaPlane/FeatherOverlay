use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::types::{ControllerSample, FrameInput, Hand, OverlayId};

use super::grab::{GrabAnchor, begin_grab, step_grab_facing_hmd};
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
                self.window(id).map_or(Affine3A::IDENTITY, |w| w.pose)
            }
            _ => Affine3A::IDENTITY,
        };
        let a = begin_grab(ctrl.pose, pose, target, &self.config.input);
        self.mode = InteractionMode::Grabbing {
            hand,
            target: a.target,
            local_dir: a.local_dir,
            local_rot: a.local_rot,
            current_dist: a.current_dist,
            smoothed_pose: a.smoothed_pose,
        };
    }

    pub(super) fn step_active_grab(&mut self, input: &FrameInput, out: &mut CommandBuffer) {
        let InteractionMode::Grabbing {
            hand,
            target,
            local_dir,
            local_rot,
            current_dist,
            smoothed_pose,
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
            super::wrist_grab::step_active_wrist_grab(self, input, hand, anchor, out);
            return;
        }
        let target_valid = match target {
            OverlayId::Desktop(id) => {
                self.desktop_visible && self.window(id).is_some_and(|w| !w.locked)
            }
            OverlayId::Keyboard => self.is_desktop_visible() && self.keyboard_visible,
            _ => false,
        };
        if !ctrl.valid || !ctrl.actions_sampled || !ctrl.grab_pressed || !target_valid {
            self.mode = if self.is_desktop_visible() {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            return;
        }
        if !ctrl.pose.is_finite() || ctrl.pose.matrix3.determinant().abs() < 1e-6 {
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
            _ => {}
        }
        out.push(AppCommand::SetOverlayTransform {
            target,
            transform: new_pose,
        });
    }
}
