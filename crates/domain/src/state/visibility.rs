use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::{DESKTOP_BAR_WIDTH_METERS, desktop_bar_relative_pose};
use crate::math;
use crate::types::{DEFAULT_OVERLAY_DISTANCE, OverlayId};

use super::lifecycle::{emit_pose, emit_vis, emit_width};
use super::{AppState, InteractionMode};

impl AppState {
    pub(super) fn set_desktop_visible(&mut self, visible: bool, out: &mut CommandBuffer) {
        if visible == self.desktop_visible {
            return;
        }
        self.desktop_visible = visible;
        self.wrist.dirty = true;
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
            self.desktop_bar.picker_open = false;
            self.desktop_bar.hovered = None;
            self.desktop_bar.pressed = None;
            self.desktop_bar.dirty = true;
            emit_vis(OverlayId::DesktopBar, false, out);
            if self.keyboard_visible {
                self.keyboard_visible = false;
                emit_vis(OverlayId::Keyboard, false, out);
            }
            emit_vis(OverlayId::Desktop, false, out);
            if !matches!(
                self.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Wrist,
                    ..
                }
            ) {
                self.mode = InteractionMode::Hidden;
            }
        } else {
            emit_pose(OverlayId::Desktop, self.desktop_pose, out);
            emit_width(OverlayId::Desktop, self.desktop_size.0, out);
            emit_vis(OverlayId::Desktop, true, out);
            self.desktop_bar_pose =
                desktop_bar_relative_pose(self.desktop_pose, self.desktop_size.1);
            emit_pose(OverlayId::DesktopBar, self.desktop_bar_pose, out);
            emit_width(OverlayId::DesktopBar, DESKTOP_BAR_WIDTH_METERS, out);
            emit_vis(OverlayId::DesktopBar, true, out);
            self.desktop_bar.dirty = true;
            self.mode = InteractionMode::Idle;
        }
    }

    pub(super) fn set_keyboard_visible(&mut self, visible: bool, out: &mut CommandBuffer) {
        if visible == self.keyboard_visible {
            return;
        }
        self.keyboard_visible = visible;
        self.wrist.dirty = true;
        if visible {
            if self.desktop_bar.picker_open {
                self.desktop_bar.picker_open = false;
                self.desktop_bar.dirty = true;
            }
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

    pub(super) fn cancel_active_interaction(&mut self, out: &mut CommandBuffer) {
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
            InteractionMode::Grabbing {
                target: OverlayId::Wrist,
                ..
            } => {
                out.push(AppCommand::SaveConfigAsync);
                self.mode = InteractionMode::Idle;
            }
            InteractionMode::Grabbing { .. } => {
                self.mode = InteractionMode::Idle;
            }
            _ => {}
        }
    }

    pub(super) fn cycle_monitor(&mut self, out: &mut CommandBuffer) {
        let count = self.monitor_layout.monitors.len();
        if count <= 1 {
            return;
        }
        let next = (self.current_monitor_idx + 1) % count;
        self.switch_to_monitor(next, out);
    }

    pub(super) fn switch_to_monitor(&mut self, index: usize, out: &mut CommandBuffer) {
        self.cancel_active_interaction(out);
        let count = self.monitor_layout.monitors.len();
        if count == 0 {
            self.current_monitor_idx = 0;
            self.desktop_bar.dirty = true;
            return;
        }
        self.current_monitor_idx = index.min(count - 1);
        self.wrist.dirty = true;
        self.recompute_desktop_size();
        self.pointer.reset_hover();
        out.push(AppCommand::SwitchMonitor {
            index: self.current_monitor_idx,
        });
        emit_width(OverlayId::Desktop, self.desktop_size.0, out);
        self.sync_keyboard_pose(out);
        self.sync_desktop_bar_pose(out);
        self.desktop_bar.dirty = true;
    }

    pub(super) fn reset_pose(&mut self, hmd_pose: Affine3A, out: &mut CommandBuffer) {
        self.cancel_active_interaction(out);
        self.desktop_pose = math::hmd_front_pose(hmd_pose, DEFAULT_OVERLAY_DISTANCE);
        emit_pose(OverlayId::Desktop, self.desktop_pose, out);
        let became_visible = !self.desktop_visible;
        if became_visible {
            self.desktop_visible = true;
            self.wrist.dirty = true;
            emit_vis(OverlayId::Desktop, true, out);
            self.mode = InteractionMode::Idle;
        }
        self.sync_desktop_bar_pose(out);
        if became_visible {
            emit_width(OverlayId::DesktopBar, DESKTOP_BAR_WIDTH_METERS, out);
            emit_vis(OverlayId::DesktopBar, true, out);
            self.desktop_bar.dirty = true;
        }
        self.sync_keyboard_pose(out);
    }
}
