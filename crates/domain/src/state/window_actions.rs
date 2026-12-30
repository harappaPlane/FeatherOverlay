use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::{
    alpha_to_opacity_percent, desktop_bar_relative_pose, opacity_percent_to_alpha,
};
use crate::types::{
    DesktopBarPopover, MAX_OPACITY_PERCENT, MIN_OPACITY_PERCENT, OverlayId, WindowId,
};

use super::lifecycle::{emit_pose, emit_width};
use super::windows::size_for_monitor;
use super::{AppState, InteractionMode, bar_radial};

impl AppState {
    pub(super) fn clear_mode_for_window(&mut self, id: WindowId, out: &mut CommandBuffer) {
        match self.mode {
            InteractionMode::ClickingOrDragging {
                target: OverlayId::Desktop(wid),
                button,
                ..
            } if wid == id => {
                self.pointer.cancel_click(button, out);
                self.mode = InteractionMode::Idle;
            }
            InteractionMode::Grabbing {
                target: OverlayId::Desktop(wid),
                ..
            }
            | InteractionMode::Hovering {
                target: OverlayId::Desktop(wid),
                ..
            } if wid == id => {
                self.mode = InteractionMode::Idle;
            }
            InteractionMode::BarInteracting { window_id, .. } if window_id == id => {
                self.mode = InteractionMode::Idle;
            }
            _ => {}
        }
        bar_radial::cancel_if_active(self, id, out);
    }

    pub(super) fn toggle_window_lock(&mut self, window_id: WindowId, out: &mut CommandBuffer) {
        let Some(win) = self.window_mut(window_id) else {
            return;
        };
        win.locked = !win.locked;
        let now_locked = win.locked;
        win.bar.dirty = true;
        if now_locked {
            if self.popover == DesktopBarPopover::WindowSettings(window_id) {
                self.popover = DesktopBarPopover::None;
            }
            bar_radial::cancel_if_active(self, window_id, out);
            match self.mode {
                InteractionMode::ClickingOrDragging {
                    target: OverlayId::Desktop(wid),
                    button,
                    ..
                } if wid == window_id => {
                    self.pointer.cancel_click(button, out);
                    self.mode = InteractionMode::Idle;
                    out.push(AppCommand::ReleaseAllInputs);
                }
                InteractionMode::Grabbing {
                    target: OverlayId::Desktop(wid),
                    ..
                } if wid == window_id => {
                    self.mode = InteractionMode::Idle;
                }
                _ => {}
            }
        }
    }

    pub(super) fn toggle_window_settings(&mut self, window_id: WindowId, out: &mut CommandBuffer) {
        if self.window(window_id).is_none_or(|w| w.locked) {
            return;
        }
        if self.popover == DesktopBarPopover::WindowSettings(window_id) {
            self.close_popover();
            return;
        }
        self.close_popover();
        self.popover = DesktopBarPopover::WindowSettings(window_id);
        self.focused_window = Some(window_id);
        if let Some(win) = self.window_mut(window_id) {
            win.bar.dirty = true;
        }
        if self.keyboard_visible {
            self.set_keyboard_visible(false, out);
        }
    }

    pub(super) fn set_window_monitor(
        &mut self,
        window_id: WindowId,
        index: usize,
        out: &mut CommandBuffer,
    ) {
        if self.window(window_id).is_none_or(|w| w.locked) {
            return;
        }
        self.clear_mode_for_window(window_id, out);
        let count = self.monitor_layout.monitors.len();
        let next_idx = if count == 0 { 0 } else { index.min(count - 1) };
        let diag = self.effective_window_diagonal(window_id);
        let new_size = size_for_monitor(&self.monitor_layout, next_idx, diag);
        let Some(win) = self.window_mut(window_id) else {
            return;
        };
        win.monitor_idx = next_idx;
        win.size = new_size;
        win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
        win.bar.dirty = true;
        let fps = win.fps;
        let bar_pose = win.bar_pose;
        self.pointer.reset_hover();

        out.push(AppCommand::AttachWindowMonitor {
            window_id,
            monitor_idx: next_idx,
            fps,
        });
        emit_width(OverlayId::Desktop(window_id), new_size.0, out);
        emit_pose(OverlayId::DesktopBar(window_id), bar_pose, out);
        if self.focused_window == Some(window_id) {
            self.sync_keyboard_pose(out);
        }
    }

    pub(super) fn set_window_fps(
        &mut self,
        window_id: WindowId,
        fps: u32,
        out: &mut CommandBuffer,
    ) {
        let Some(win) = self.window_mut(window_id) else {
            return;
        };
        if win.locked {
            return;
        }
        let clamped = fps.clamp(5, 144);
        if win.fps != clamped {
            win.fps = clamped;
            win.bar.dirty = true;
            out.push(AppCommand::SetWindowFps {
                window_id,
                fps: clamped,
            });
        }
    }

    pub(super) fn set_window_opacity(
        &mut self,
        window_id: WindowId,
        percent: u8,
        out: &mut CommandBuffer,
    ) {
        let Some(win) = self.window_mut(window_id) else {
            return;
        };
        if win.locked {
            return;
        }
        let pct = percent.clamp(MIN_OPACITY_PERCENT, MAX_OPACITY_PERCENT);
        let alpha = opacity_percent_to_alpha(pct);
        if alpha_to_opacity_percent(win.opacity) != pct || (win.opacity - alpha).abs() > 1e-4 {
            win.opacity = alpha;
            win.bar.dirty = true;
            out.push(AppCommand::SetOverlayAlpha {
                target: OverlayId::Desktop(window_id),
                alpha,
            });
        }
    }

    pub(super) fn cycle_focused_monitor(&mut self, out: &mut CommandBuffer) {
        let count = self.monitor_layout.monitors.len();
        if count <= 1 || !self.desktop_visible {
            return;
        }
        let target_id = self
            .focused_window
            .filter(|&id| self.window(id).is_some_and(|w| !w.locked))
            .or_else(|| {
                self.windows
                    .iter()
                    .flatten()
                    .find(|w| !w.locked)
                    .map(|w| w.id)
            });
        let Some(id) = target_id else {
            return;
        };
        let next = self.window(id).map_or(0, |w| (w.monitor_idx + 1) % count);
        self.set_window_monitor(id, next, out);
    }
}
