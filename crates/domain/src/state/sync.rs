use crate::commands::{AppCommand, CommandBuffer};
use crate::config::AppConfig;
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::monitor::MonitorLayout;
use crate::types::{MAX_DESKTOP_WINDOWS, OverlayId};

use super::lifecycle::{emit_pose, emit_width};
use super::windows::size_for_monitor;
use super::{AppState, InteractionMode};

impl AppState {
    /// Updates the OS monitor layout and remaps each window's monitor index via `remapped`,
    /// recomputing window physical sizes and bar poses in-place.
    pub fn remap_window_monitors(
        &mut self,
        layout: MonitorLayout,
        remapped: [Option<usize>; MAX_DESKTOP_WINDOWS],
    ) {
        self.monitor_layout = layout;
        let count = self.monitor_layout.monitors.len();
        let primary = self.monitor_layout.primary_index();
        for (slot_idx, slot) in self.windows.iter_mut().enumerate() {
            let Some(win) = slot else { continue };
            let next_idx = if count == 0 {
                0
            } else if let Some(mapped) = remapped[slot_idx] {
                mapped.min(count - 1)
            } else if win.monitor_idx < count {
                win.monitor_idx
            } else {
                primary.min(count - 1)
            };
            let diag = win
                .custom_diagonal_meters
                .unwrap_or(self.config.display.diagonal_meters);
            win.monitor_idx = next_idx;
            win.size = size_for_monitor(&self.monitor_layout, next_idx, diag);
            win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
            win.bar.dirty = true;
        }
        self.windows_layout_dirty = true;
        self.pointer.reset_hover();
        self.wrist.dirty = true;

        let mode = self.mode;
        if let InteractionMode::MonitorRadial { window_id, .. } = mode {
            if let Some(win) = self.window_mut(window_id) {
                win.bar.hovered = None;
                win.bar.pressed = None;
                win.bar.dirty = true;
            }
            self.mode = if self.is_desktop_visible() {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
        }
    }

    /// Updates the OS monitor layout while keeping each window's current index (clamped).
    pub fn set_monitor_layout(&mut self, layout: MonitorLayout) {
        self.remap_window_monitors(layout, [None; MAX_DESKTOP_WINDOWS]);
    }

    pub(super) fn recompute_all_window_sizes(&mut self, out: &mut CommandBuffer) {
        super::bar_radial::cancel_any_active(self, out);
        let diag = self.config.display.diagonal_meters;
        let visible = self.desktop_visible;
        for slot in &mut self.windows {
            let Some(win) = slot else { continue };
            if win.custom_diagonal_meters.is_some() {
                continue;
            }
            win.size = size_for_monitor(&self.monitor_layout, win.monitor_idx, diag);
            win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
            if visible {
                emit_width(OverlayId::Desktop(win.id), win.size.0, out);
                emit_pose(OverlayId::DesktopBar(win.id), win.bar_pose, out);
            }
        }
    }

    pub(super) fn flush_dirty_window_layouts(&mut self, out: &mut CommandBuffer) {
        if !self.windows_layout_dirty {
            return;
        }
        self.windows_layout_dirty = false;
        if !self.desktop_visible {
            return;
        }
        for win in self.windows.iter().flatten() {
            emit_width(OverlayId::Desktop(win.id), win.size.0, out);
            emit_pose(OverlayId::DesktopBar(win.id), win.bar_pose, out);
        }
        self.sync_keyboard_pose(out);
    }

    pub(super) fn sync_external_config(&mut self, cfg: &AppConfig, out: &mut CommandBuffer) {
        if *cfg == self.last_external_config {
            return;
        }
        let prev_ext = self.last_external_config;
        self.last_external_config = *cfg;
        if *cfg == self.config {
            return;
        }
        let prev = self.config;
        self.config = *cfg;
        self.settings.dirty = true;
        if !cfg.keyboard.repeat_enabled {
            self.keyboard.clear_repeat();
        }
        if let InteractionMode::Grabbing {
            target,
            scale: Some(_),
            ..
        } = self.mode
        {
            if target == OverlayId::Keyboard
                && (prev_ext.keyboard.width_meters - cfg.keyboard.width_meters).abs() <= 1e-5
            {
                self.config.keyboard.width_meters = prev.keyboard.width_meters;
            }
            if target == OverlayId::Wrist
                && (prev_ext.wrist.width_meters - cfg.wrist.width_meters).abs() <= 1e-5
            {
                self.config.wrist.width_meters = prev.wrist.width_meters;
            }
        }

        if prev.wrist.media_player_visible != cfg.wrist.media_player_visible {
            self.wrist.media_open = cfg.wrist.media_player_visible;
            self.wrist.dirty = true;
            self.wrist.media_dirty = true;
        }
        let kb_preset_changed =
            prev.keyboard.layout != cfg.keyboard.layout || prev.keyboard.size != cfg.keyboard.size;
        if kb_preset_changed {
            self.keyboard.release_all_silent(prev.keyboard.layout, out);
            out.push(AppCommand::SetKeyboardLayout {
                kind: cfg.keyboard.layout,
                size: cfg.keyboard.size,
            });
        }
        let mut keyboard_pose_dirty = kb_preset_changed;
        if (prev.display.diagonal_meters - cfg.display.diagonal_meters).abs() > 1e-5 {
            let had_dirty_layout = std::mem::take(&mut self.windows_layout_dirty);
            self.recompute_all_window_sizes(out);
            if had_dirty_layout && self.desktop_visible {
                for win in self.windows.iter().flatten() {
                    if win.custom_diagonal_meters.is_some() {
                        emit_width(OverlayId::Desktop(win.id), win.size.0, out);
                        emit_pose(OverlayId::DesktopBar(win.id), win.bar_pose, out);
                    }
                }
            }
            keyboard_pose_dirty = true;
        }
        if prev.keyboard.size != cfg.keyboard.size
            || (prev.keyboard.width_meters - self.config.keyboard.width_meters).abs() > 1e-5
        {
            keyboard_pose_dirty = true;
            if self.keyboard_visible {
                out.push(AppCommand::SetOverlayWidth {
                    target: OverlayId::Keyboard,
                    width_meters: self.effective_keyboard_width(),
                });
            }
        }
        if (prev.keyboard.tilt_degrees - cfg.keyboard.tilt_degrees).abs() > 1e-5 {
            keyboard_pose_dirty = true;
        }
        if keyboard_pose_dirty {
            self.sync_keyboard_pose(out);
        }
        if prev.ui.language != cfg.ui.language {
            for win in self.windows.iter_mut().flatten() {
                win.bar.dirty = true;
            }
            self.wrist.media_dirty = true;
            self.wrist.battery_dirty = true;
            self.wrist.toast_dirty = true;
        }
        self.wrist.dirty = true;
    }
}
