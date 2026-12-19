use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::math;
use crate::types::{
    ControllerSample, DEFAULT_OVERLAY_DISTANCE, FrameInput, Hand, LaserVisual, OverlayId,
};

use super::{AppState, InteractionMode};

pub(super) fn edges_of(c: &ControllerSample) -> [bool; 5] {
    if !c.valid {
        return [false; 5];
    }
    [
        c.grab_pressed,
        c.toggle_overlay,
        c.toggle_keyboard,
        c.switch_monitor,
        c.reset_overlay_pose,
    ]
}

fn emit_vis(target: OverlayId, visible: bool, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayVisible { target, visible });
}

fn emit_pose(target: OverlayId, transform: Affine3A, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayTransform { target, transform });
}

fn emit_width(target: OverlayId, width_meters: f32, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayWidth {
        target,
        width_meters,
    });
}

impl AppState {
    pub(super) fn controller<'a>(&self, input: &'a FrameInput, hand: Hand) -> &'a ControllerSample {
        match hand {
            Hand::Left => &input.left,
            Hand::Right => &input.right,
        }
    }

    pub(super) fn prev_edges(&self, hand: Hand) -> [bool; 5] {
        match hand {
            Hand::Left => self.prev_left,
            Hand::Right => self.prev_right,
        }
    }

    pub(super) fn recompute_desktop_size(&mut self) {
        let (pw, ph) = self
            .monitor_layout
            .monitors
            .get(self.current_monitor_idx)
            .filter(|m| m.width > 0 && m.height > 0)
            .map_or((1920, 1080), |m| (m.width as u32, m.height as u32));
        if let Some(dims) = math::size_from_diagonal(self.config.display.diagonal_meters, pw, ph) {
            self.desktop_size = dims;
        }
    }

    pub(super) fn compute_keyboard_pose(&self) -> Affine3A {
        math::keyboard_relative_pose(
            self.desktop_pose,
            self.desktop_size.1,
            self.config.keyboard.tilt_degrees,
        )
    }

    pub(super) fn sync_keyboard_pose(&mut self, out: &mut CommandBuffer) {
        self.keyboard_pose = self.compute_keyboard_pose();
        if self.keyboard_visible {
            emit_pose(OverlayId::Keyboard, self.keyboard_pose, out);
        }
    }

    pub(super) fn handle_global_edges(&mut self, input: &FrameInput, out: &mut CommandBuffer) {
        let le = edges_of(&input.left);
        let re = edges_of(&input.right);
        if (le[1] && !self.prev_left[1]) || (re[1] && !self.prev_right[1]) {
            self.set_desktop_visible(!self.desktop_visible, out);
        }
        if ((le[2] && !self.prev_left[2]) || (re[2] && !self.prev_right[2])) && self.desktop_visible
        {
            self.set_keyboard_visible(!self.keyboard_visible, out);
        }
        if (le[3] && !self.prev_left[3]) || (re[3] && !self.prev_right[3]) {
            self.cycle_monitor(out);
        }
        if (le[4] && !self.prev_left[4]) || (re[4] && !self.prev_right[4]) {
            self.reset_pose(input.hmd_pose, out);
        }
    }

    pub(super) fn set_desktop_visible(&mut self, visible: bool, out: &mut CommandBuffer) {
        if visible == self.desktop_visible {
            return;
        }
        self.desktop_visible = visible;
        if !visible {
            if let InteractionMode::ClickingOrDragging {
                target: OverlayId::Desktop,
                button,
                ..
            } = self.mode
            {
                self.pointer.cancel_click(button, out);
            }
            self.keyboard.release_all(self.config.keyboard.layout, out);
            self.pointer.reset_hover();
            out.push(AppCommand::ReleaseAllInputs);
            if self.keyboard_visible {
                self.keyboard_visible = false;
                emit_vis(OverlayId::Keyboard, false, out);
            }
            emit_vis(OverlayId::Desktop, false, out);
            self.mode = InteractionMode::Hidden;
        } else {
            emit_pose(OverlayId::Desktop, self.desktop_pose, out);
            emit_width(OverlayId::Desktop, self.desktop_size.0, out);
            emit_vis(OverlayId::Desktop, true, out);
            self.mode = InteractionMode::Idle;
        }
    }

    pub(super) fn set_keyboard_visible(&mut self, visible: bool, out: &mut CommandBuffer) {
        if visible == self.keyboard_visible {
            return;
        }
        self.keyboard_visible = visible;
        if visible {
            self.keyboard_pose = self.compute_keyboard_pose();
            emit_pose(OverlayId::Keyboard, self.keyboard_pose, out);
            emit_width(OverlayId::Keyboard, self.config.keyboard.width_meters, out);
            emit_vis(OverlayId::Keyboard, true, out);
        } else {
            if matches!(
                self.mode,
                InteractionMode::ClickingOrDragging {
                    target: OverlayId::Keyboard,
                    ..
                }
            ) {
                self.mode = InteractionMode::Idle;
            }
            self.keyboard.release_all(self.config.keyboard.layout, out);
            emit_vis(OverlayId::Keyboard, false, out);
        }
    }

    fn cancel_active_interaction(&mut self, out: &mut CommandBuffer) {
        match self.mode {
            InteractionMode::ClickingOrDragging {
                target: OverlayId::Desktop,
                button,
                ..
            } => {
                self.pointer.cancel_click(button, out);
                self.mode = InteractionMode::Idle;
            }
            InteractionMode::ClickingOrDragging {
                target: OverlayId::Keyboard,
                ..
            } => {
                self.keyboard
                    .release_active_key(self.config.keyboard.layout, out);
                self.mode = InteractionMode::Idle;
            }
            InteractionMode::Grabbing { .. } => {
                self.mode = InteractionMode::Idle;
            }
            _ => {}
        }
    }

    pub(super) fn cycle_monitor(&mut self, out: &mut CommandBuffer) {
        self.cancel_active_interaction(out);
        let count = self.monitor_layout.monitors.len();
        if count == 0 {
            self.current_monitor_idx = 0;
            return;
        }
        self.current_monitor_idx = (self.current_monitor_idx + 1) % count;
        self.recompute_desktop_size();
        self.pointer.reset_hover();
        out.push(AppCommand::SwitchMonitor {
            index: self.current_monitor_idx,
        });
        emit_width(OverlayId::Desktop, self.desktop_size.0, out);
        self.sync_keyboard_pose(out);
    }

    pub(super) fn reset_pose(&mut self, hmd_pose: Affine3A, out: &mut CommandBuffer) {
        self.cancel_active_interaction(out);
        self.desktop_pose = math::hmd_front_pose(hmd_pose, DEFAULT_OVERLAY_DISTANCE);
        emit_pose(OverlayId::Desktop, self.desktop_pose, out);
        if !self.desktop_visible {
            self.desktop_visible = true;
            emit_vis(OverlayId::Desktop, true, out);
            self.mode = InteractionMode::Idle;
        }
        self.sync_keyboard_pose(out);
    }

    pub(super) fn sync_high_priority_and_laser(
        &mut self,
        laser: LaserVisual,
        out: &mut CommandBuffer,
    ) {
        let hp = self.is_high_priority_active();
        if hp != self.last_high_priority {
            self.last_high_priority = hp;
            out.push(AppCommand::SetHighPriorityActionSet { active: hp });
        }
        if laser.visible || self.last_laser_visible {
            self.last_laser_visible = laser.visible;
            out.push(AppCommand::UpdateLaser(laser));
        }
    }
}
