use glam::{Affine3A, Vec3};

use crate::commands::CommandBuffer;
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::math;
use crate::settings::SETTINGS_SPAWN_DISTANCE_METERS;
use crate::types::{DEFAULT_OVERLAY_DISTANCE, MAX_DESKTOP_WINDOWS, OverlayId, WindowId};

use super::AppState;
use super::lifecycle::emit_pose;

const GATHER_GAP_X: f32 = 0.12;
const GATHER_GAP_Y: f32 = 0.14;

fn gather_grid_offset(idx: usize, total: usize, cell_w: f32, cell_h: f32) -> Vec3 {
    let rows = total.div_ceil(2);
    let row = idx / 2;
    let col = idx % 2;
    let is_sole_last = total % 2 == 1 && idx + 1 == total;
    let x = if is_sole_last {
        0.0
    } else if col == 0 {
        -0.5 * cell_w
    } else {
        0.5 * cell_w
    };
    let y = ((rows as f32 - 1.0) * 0.5 - row as f32) * cell_h;
    Vec3::new(x, y, 0.0)
}

impl AppState {
    /// Restores every gathered window to its saved `pre_gather_pose` and ends gather mode.
    pub(super) fn cancel_gather(&mut self, out: &mut CommandBuffer) {
        if !self.gather_active {
            return;
        }
        self.gather_active = false;
        let visible = self.desktop_visible;
        for slot in &mut self.windows {
            let Some(win) = slot else { continue };
            if let Some(orig) = win.pre_gather_pose.take() {
                win.pose = orig;
                win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
                if visible {
                    emit_pose(OverlayId::Desktop(win.id), win.pose, out);
                    emit_pose(OverlayId::DesktopBar(win.id), win.bar_pose, out);
                }
            }
        }
        if self.keyboard_visible {
            self.sync_keyboard_pose(out);
        }
        self.wrist.dirty = true;
    }

    /// Commits `chosen_id` at its current gathered pose and immediately restores all other
    /// gathered windows to their saved `pre_gather_pose`.
    pub(super) fn commit_gather(&mut self, chosen_id: WindowId, out: &mut CommandBuffer) {
        if !self.gather_active {
            return;
        }
        self.gather_active = false;
        let visible = self.desktop_visible;
        for slot in &mut self.windows {
            let Some(win) = slot else { continue };
            let saved = win.pre_gather_pose.take();
            if win.id == chosen_id {
                continue;
            }
            if let Some(orig) = saved {
                win.pose = orig;
                win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
                if visible {
                    emit_pose(OverlayId::Desktop(win.id), win.pose, out);
                    emit_pose(OverlayId::DesktopBar(win.id), win.bar_pose, out);
                }
            }
        }
        if self.keyboard_visible {
            self.sync_keyboard_pose(out);
        }
        self.wrist.dirty = true;
    }

    /// Restores gathered windows in-place without emitting transforms (used when hiding all).
    pub(super) fn restore_gather_silent(&mut self) {
        if !self.gather_active {
            return;
        }
        self.gather_active = false;
        for slot in &mut self.windows {
            let Some(win) = slot else { continue };
            if let Some(orig) = win.pre_gather_pose.take() {
                win.pose = orig;
                win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
            }
        }
    }

    /// Executes HMD front reset / 2-column grid front picker (`GatherPicker`).
    pub(super) fn reset_pose(&mut self, hmd_pose: Affine3A, out: &mut CommandBuffer) {
        self.close_popover();
        if self.keyboard_visible {
            self.set_keyboard_visible(false, out);
        }
        self.cancel_active_interaction(out);
        if self.settings.visible {
            self.settings.pose = math::hmd_front_pose(hmd_pose, SETTINGS_SPAWN_DISTANCE_METERS);
            emit_pose(OverlayId::Settings, self.settings.pose, out);
        }

        if self.gather_active {
            self.cancel_gather(out);
            return;
        }
        if !self.desktop_visible {
            return;
        }

        let mut targets = [0u8; MAX_DESKTOP_WINDOWS];
        let mut count = 0usize;
        let mut max_w = 0.0f32;
        let mut max_h = 0.0f32;
        for win in self.windows.iter().flatten() {
            if !win.locked {
                targets[count] = win.id;
                count += 1;
                max_w = max_w.max(win.size.0);
                max_h = max_h.max(win.size.1);
            }
        }
        if count == 0 {
            return;
        }

        let base = math::hmd_front_pose(hmd_pose, DEFAULT_OVERLAY_DISTANCE);
        if count == 1 {
            let id = targets[0];
            if let Some(win) = self.window_mut(id) {
                win.pose = base;
                win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
                win.pre_gather_pose = None;
                let bar_pose = win.bar_pose;
                emit_pose(OverlayId::Desktop(id), base, out);
                emit_pose(OverlayId::DesktopBar(id), bar_pose, out);
                self.focused_window = Some(id);
            }
            return;
        }

        let cell_w = max_w + GATHER_GAP_X;
        let cell_h = max_h + GATHER_GAP_Y;
        for (i, &id) in targets[..count].iter().enumerate() {
            let offset = gather_grid_offset(i, count, cell_w, cell_h);
            let grid_pose = base * Affine3A::from_translation(offset);
            if let Some(win) = self.window_mut(id) {
                win.pre_gather_pose = Some(win.pose);
                win.pose = grid_pose;
                win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
                let bar_pose = win.bar_pose;
                emit_pose(OverlayId::Desktop(id), grid_pose, out);
                emit_pose(OverlayId::DesktopBar(id), bar_pose, out);
            }
        }
        self.gather_active = true;
        self.wrist.dirty = true;
    }
}
