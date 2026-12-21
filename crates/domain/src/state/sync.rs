use crate::commands::{AppCommand, CommandBuffer};
use crate::config::AppConfig;
use crate::desktop_bar::{DESKTOP_BAR_WIDTH_METERS, desktop_bar_relative_pose};
use crate::math;
use crate::types::{DEFAULT_OVERLAY_DISTANCE, FrameInput, OverlayId};

use super::AppState;

impl AppState {
    pub(super) fn ensure_desktop_placed_and_sized(
        &mut self,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) {
        if !self.has_placed_desktop {
            self.has_placed_desktop = true;
            self.desktop_width_dirty = false;
            self.desktop_pose = math::hmd_front_pose(input.hmd_pose, DEFAULT_OVERLAY_DISTANCE);
            self.keyboard_pose = self.compute_keyboard_pose();
            out.push(AppCommand::SetOverlayTransform {
                target: OverlayId::Desktop,
                transform: self.desktop_pose,
            });
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
            out.push(AppCommand::SetOverlayAlpha {
                target: OverlayId::Desktop,
                alpha: self.config.display.opacity,
            });
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::Desktop,
                visible: self.desktop_visible,
            });
            self.desktop_bar_pose =
                desktop_bar_relative_pose(self.desktop_pose, self.desktop_size.1);
            out.push(AppCommand::SetOverlayTransform {
                target: OverlayId::DesktopBar,
                transform: self.desktop_bar_pose,
            });
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::DesktopBar,
                width_meters: DESKTOP_BAR_WIDTH_METERS,
            });
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::DesktopBar,
                visible: self.desktop_visible,
            });
            self.desktop_bar.dirty = true;
        } else if self.desktop_width_dirty {
            self.desktop_width_dirty = false;
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
            self.sync_keyboard_pose(out);
            self.sync_desktop_bar_pose(out);
        }
    }

    pub(super) fn sync_external_config(&mut self, cfg: &AppConfig, out: &mut CommandBuffer) {
        if *cfg == self.last_external_config {
            return;
        }
        self.last_external_config = *cfg;
        if *cfg == self.config {
            return;
        }
        let prev = self.config;
        self.config = *cfg;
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
            self.recompute_desktop_size();
            self.desktop_width_dirty = false;
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
            self.sync_desktop_bar_pose(out);
            keyboard_pose_dirty = true;
        }
        if prev.keyboard.size != cfg.keyboard.size
            || (prev.keyboard.width_meters - cfg.keyboard.width_meters).abs() > 1e-5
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
        if (prev.display.opacity - cfg.display.opacity).abs() > 1e-5 {
            out.push(AppCommand::SetOverlayAlpha {
                target: OverlayId::Desktop,
                alpha: cfg.display.opacity,
            });
        }
        self.wrist.dirty = true;
    }
}
