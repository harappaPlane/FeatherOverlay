use glam::{Affine3A, Vec3};

use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::{DESKTOP_BAR_WIDTH_METERS, DesktopBarState, desktop_bar_relative_pose};
use crate::math;
use crate::monitor::MonitorLayout;
use crate::types::{
    DEFAULT_OVERLAY_DISTANCE, DesktopBarPopover, MAX_DESKTOP_WINDOWS, OverlayId, WindowId,
};

use super::lifecycle::{emit_pose, emit_vis, emit_width};
use super::{AppState, DesktopWindowState, InteractionMode};

const ADD_OFFSETS: [(f32, f32, f32); MAX_DESKTOP_WINDOWS] = [
    (0.0, 0.0, 0.0),
    (0.18, -0.04, 0.04),
    (-0.18, -0.04, 0.08),
    (0.32, 0.04, 0.12),
    (-0.32, 0.04, 0.16),
    (0.10, 0.10, 0.20),
    (-0.10, 0.10, 0.24),
    (0.0, -0.10, 0.28),
];

pub(super) fn size_for_monitor(
    layout: &MonitorLayout,
    monitor_idx: usize,
    diagonal_meters: f32,
) -> (f32, f32) {
    let (pw, ph) = layout
        .monitors
        .get(monitor_idx)
        .filter(|m| m.width > 0 && m.height > 0)
        .map_or((1920, 1080), |m| (m.width as u32, m.height as u32));
    math::size_from_diagonal(diagonal_meters, pw, ph).unwrap_or((1.2, 0.675))
}

impl AppState {
    pub(super) fn effective_window_diagonal(&self, id: WindowId) -> f32 {
        self.window(id)
            .and_then(|w| w.custom_diagonal_meters)
            .unwrap_or(self.config.display.diagonal_meters)
    }

    pub(super) fn first_window_id(&self) -> Option<WindowId> {
        self.windows.iter().flatten().next().map(|w| w.id)
    }

    pub(super) fn pick_new_window_monitor(&self) -> usize {
        let count = self.monitor_layout.monitors.len();
        if self.window_count() == 0 {
            let initial = self.config.display.initial_monitor;
            return if initial < count { initial } else { 0 };
        }
        for idx in 0..count {
            let used = self
                .windows
                .iter()
                .flatten()
                .any(|win| win.monitor_idx == idx);
            if !used {
                return idx;
            }
        }
        self.monitor_layout.primary_index()
    }

    pub(super) fn close_popover(&mut self) {
        if let DesktopBarPopover::WindowSettings(prev_id) = self.popover {
            self.popover = DesktopBarPopover::None;
            if let Some(win) = self.window_mut(prev_id) {
                win.bar.dirty = true;
            }
        }
    }

    /// Adds a new desktop window in front of the HMD (preferring an undisplayed monitor).
    /// Returns `None` when `MAX_DESKTOP_WINDOWS` (8) is already reached.
    pub fn add_window(&mut self, hmd_pose: Affine3A, out: &mut CommandBuffer) -> Option<WindowId> {
        let slot_idx = self.windows.iter().position(Option::is_none)?;
        let id = slot_idx as WindowId;

        if self.gather_active {
            self.cancel_gather(out);
        }
        if !self.desktop_visible && self.window_count() > 0 {
            self.set_desktop_visible(true, out);
        }

        let existing = self.window_count();
        let monitor_idx = self.pick_new_window_monitor();
        let (ox, oy, oz) = ADD_OFFSETS[existing.min(MAX_DESKTOP_WINDOWS - 1)];
        let base = math::hmd_front_pose(hmd_pose, DEFAULT_OVERLAY_DISTANCE);
        let pose = base * Affine3A::from_translation(Vec3::new(ox, oy, oz));
        let size = size_for_monitor(
            &self.monitor_layout,
            monitor_idx,
            self.config.display.diagonal_meters,
        );
        let bar_pose = desktop_bar_relative_pose(pose, size.1);
        let fps = self.config.performance.capture_fps.clamp(5, 144);
        let opacity = if self.config.display.opacity.is_finite() {
            self.config.display.opacity.clamp(0.1, 1.0)
        } else {
            1.0
        };

        self.windows[slot_idx] = Some(DesktopWindowState {
            id,
            monitor_idx,
            fps,
            opacity,
            locked: false,
            pose,
            bar_pose,
            size,
            custom_diagonal_meters: None,
            pre_gather_pose: None,
            bar: DesktopBarState::default(),
        });
        self.desktop_visible = true;
        self.focused_window = Some(id);
        if self.mode == InteractionMode::Hidden {
            self.mode = InteractionMode::Idle;
        }
        self.wrist.dirty = true;

        out.push(AppCommand::AttachWindowMonitor {
            window_id: id,
            monitor_idx,
            fps,
        });
        emit_pose(OverlayId::Desktop(id), pose, out);
        emit_width(OverlayId::Desktop(id), size.0, out);
        out.push(AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop(id),
            alpha: opacity,
        });
        emit_vis(OverlayId::Desktop(id), true, out);
        emit_pose(OverlayId::DesktopBar(id), bar_pose, out);
        emit_width(OverlayId::DesktopBar(id), DESKTOP_BAR_WIDTH_METERS, out);
        emit_vis(OverlayId::DesktopBar(id), true, out);
        Some(id)
    }

    /// Deletes a desktop window (allowed even while locked) and emits `DetachWindow`.
    pub fn delete_window(&mut self, id: WindowId, out: &mut CommandBuffer) {
        if self.window(id).is_none() {
            return;
        }
        if self.gather_active {
            self.commit_gather(id, out);
        }
        if self.popover == DesktopBarPopover::WindowSettings(id) {
            self.popover = DesktopBarPopover::None;
        }
        self.clear_mode_for_window(id, out);

        self.windows[id as usize] = None;
        emit_vis(OverlayId::DesktopBar(id), false, out);
        emit_vis(OverlayId::Desktop(id), false, out);
        out.push(AppCommand::DetachWindow { window_id: id });

        if self.focused_window == Some(id) {
            self.focused_window = self.first_window_id();
        }
        if self.window_count() == 0 {
            self.desktop_visible = false;
            self.popover = DesktopBarPopover::None;
            self.gather_active = false;
            self.focused_window = None;
            if self.keyboard_visible {
                self.set_keyboard_visible(false, out);
            }
            self.pointer.reset_hover();
            out.push(AppCommand::ReleaseAllInputs);
            if !matches!(
                self.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Wrist | OverlayId::Settings,
                    ..
                } | InteractionMode::SettingsInteracting { .. }
            ) {
                self.flush_keyboard_scale_save(out);
                self.mode = if self.settings.visible {
                    InteractionMode::Idle
                } else {
                    InteractionMode::Hidden
                };
                self.high_priority_hands = [false; 2];
            }
        } else if self.keyboard_visible {
            self.sync_keyboard_pose(out);
        }
        self.wrist.dirty = true;
    }
}
