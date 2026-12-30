use crate::commands::{AppCommand, CommandBuffer};
use crate::settings::{SettingChangeFlags, SettingId, apply_setting_slider};
use crate::types::{KeyboardLayoutKind, OverlayId};

use super::AppState;

impl AppState {
    pub(super) fn apply_setting_change_flags(
        &mut self,
        flags: SettingChangeFlags,
        prev_layout: KeyboardLayoutKind,
        out: &mut CommandBuffer,
    ) {
        if !flags.changed {
            return;
        }
        if flags.windows_size {
            self.recompute_all_window_sizes(out);
            self.sync_keyboard_pose(out);
        }
        if flags.keyboard_layout {
            self.keyboard.release_all_silent(prev_layout, out);
            out.push(AppCommand::SetKeyboardLayout {
                kind: self.config.keyboard.layout,
                size: self.config.keyboard.size,
            });
            if self.keyboard_visible {
                out.push(AppCommand::SetOverlayWidth {
                    target: OverlayId::Keyboard,
                    width_meters: self.effective_keyboard_width(),
                });
            }
            self.sync_keyboard_pose(out);
        } else if flags.keyboard_pose {
            if self.keyboard_visible {
                out.push(AppCommand::SetOverlayWidth {
                    target: OverlayId::Keyboard,
                    width_meters: self.effective_keyboard_width(),
                });
            }
            self.sync_keyboard_pose(out);
        }
        if flags.wrist_dirty {
            self.wrist.dirty = true;
            self.wrist.media_open = self.config.wrist.media_player_visible;
            self.wrist.media_dirty = true;
        }
        if flags.bars_dirty || flags.language {
            for win in self.windows.iter_mut().flatten() {
                win.bar.dirty = true;
            }
            self.wrist.media_dirty = true;
            self.wrist.battery_dirty = true;
            self.wrist.toast_dirty = true;
            self.wrist.dirty = true;
        }
        if flags.repeat_clear {
            self.keyboard.clear_repeat();
        }
        if flags.window_opacity {
            let alpha = if self.config.display.opacity.is_finite() {
                self.config.display.opacity.clamp(0.1, 1.0)
            } else {
                1.0
            };
            let visible = self.desktop_visible;
            for win in self.windows.iter_mut().flatten() {
                win.opacity = alpha;
                win.bar.dirty = true;
                if visible {
                    out.push(AppCommand::SetOverlayAlpha {
                        target: OverlayId::Desktop(win.id),
                        alpha,
                    });
                }
            }
        }
        self.settings.dirty = true;
    }

    pub(super) fn apply_settings_slider_live(
        &mut self,
        id: SettingId,
        ratio: f32,
        out: &mut CommandBuffer,
    ) -> bool {
        let prev_layout = self.config.keyboard.layout;
        let flags = apply_setting_slider(id, ratio, &mut self.config);
        if !flags.changed {
            return false;
        }
        self.settings.slider_dirty = true;
        self.apply_setting_change_flags(flags, prev_layout, out);
        true
    }
}
