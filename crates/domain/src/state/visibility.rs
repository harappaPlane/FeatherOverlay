use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::{DESKTOP_BAR_WIDTH_METERS, desktop_bar_relative_pose};
use crate::types::OverlayId;

use super::lifecycle::{emit_pose, emit_vis, emit_width};
use super::{AppState, InteractionMode, bar_radial};

impl AppState {
    pub(super) fn flush_keyboard_scale_save(&self, out: &mut CommandBuffer) {
        if matches!(
            self.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Keyboard,
                scale: Some(s),
                ..
            } if s.dirty
        ) {
            out.push(AppCommand::SaveConfigAsync);
        }
    }

    /// Toggles all desktop windows on/off; if zero windows exist, automatically adds one.
    pub(super) fn toggle_desktop(&mut self, hmd_pose: Affine3A, out: &mut CommandBuffer) {
        if self.window_count() == 0 {
            self.add_window(hmd_pose, out);
        } else {
            self.set_desktop_visible(!self.desktop_visible, out);
        }
    }

    pub(super) fn set_desktop_visible(&mut self, visible: bool, out: &mut CommandBuffer) {
        if visible == self.desktop_visible {
            return;
        }
        if visible && self.window_count() == 0 {
            return;
        }
        self.desktop_visible = visible;
        self.wrist.dirty = true;
        if !visible {
            self.restore_gather_silent();
            self.close_popover();
            bar_radial::cancel_any_active(self, out);
            if let InteractionMode::ClickingOrDragging {
                target: OverlayId::Desktop(_),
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
            for slot in &mut self.windows {
                let Some(win) = slot else { continue };
                win.bar.hovered = None;
                win.bar.pressed = None;
                win.bar.dirty = true;
                emit_vis(OverlayId::DesktopBar(win.id), false, out);
                emit_vis(OverlayId::Desktop(win.id), false, out);
            }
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
        } else {
            for slot in &mut self.windows {
                let Some(win) = slot else { continue };
                win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
                win.bar.dirty = true;
                emit_pose(OverlayId::Desktop(win.id), win.pose, out);
                emit_width(OverlayId::Desktop(win.id), win.size.0, out);
                out.push(AppCommand::SetOverlayAlpha {
                    target: OverlayId::Desktop(win.id),
                    alpha: win.opacity,
                });
                emit_vis(OverlayId::Desktop(win.id), true, out);
                emit_pose(OverlayId::DesktopBar(win.id), win.bar_pose, out);
                emit_width(OverlayId::DesktopBar(win.id), DESKTOP_BAR_WIDTH_METERS, out);
                emit_vis(OverlayId::DesktopBar(win.id), true, out);
            }
            if !matches!(
                self.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Wrist | OverlayId::Settings,
                    ..
                } | InteractionMode::SettingsInteracting { .. }
            ) {
                self.mode = InteractionMode::Idle;
            }
        }
    }

    pub(super) fn set_keyboard_visible(&mut self, visible: bool, out: &mut CommandBuffer) {
        if visible == self.keyboard_visible {
            return;
        }
        if visible && !self.is_desktop_visible() {
            return;
        }
        self.keyboard_visible = visible;
        self.wrist.dirty = true;
        if visible {
            self.close_popover();
            self.keyboard_pose = self.compute_keyboard_pose();
            emit_pose(OverlayId::Keyboard, self.keyboard_pose, out);
            emit_width(OverlayId::Keyboard, self.effective_keyboard_width(), out);
            emit_vis(OverlayId::Keyboard, true, out);
            out.push(AppCommand::RedrawKeyboardFull);
        } else {
            // Intentionally keep `Grabbing { target: Keyboard, .. }` active here: `toggle_keyboard`
            // lets `step_active_grab` flush `SaveConfigAsync` and reach `Idle` without hovering
            // behind the keyboard, whereas `set_desktop_visible(false)` / `delete_window` /
            // `cancel_active_interaction` call `flush_keyboard_scale_save` before changing `mode`.
            let fallback = if self.is_desktop_visible() {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            if let InteractionMode::ClickingOrDragging {
                target: OverlayId::Keyboard,
                ..
            } = self.mode
            {
                self.mode = fallback;
            }
            self.keyboard.release_all(self.config.keyboard.layout, out);
            emit_vis(OverlayId::Keyboard, false, out);
        }
    }

    pub(super) fn cancel_active_interaction(&mut self, out: &mut CommandBuffer) {
        bar_radial::cancel_any_active(self, out);
        self.grab_scale_rearm = false;
        let fallback = if self.is_desktop_visible() || self.settings.visible {
            InteractionMode::Idle
        } else {
            InteractionMode::Hidden
        };
        match self.mode {
            InteractionMode::ClickingOrDragging {
                target: OverlayId::Desktop(_),
                button,
                ..
            } => {
                self.pointer.cancel_click(button, out);
                self.mode = fallback;
            }
            InteractionMode::ClickingOrDragging {
                hand,
                target: OverlayId::Keyboard,
                ..
            } => {
                self.keyboard
                    .release_key_for_hand(hand, self.config.keyboard.layout, out);
                self.mode = fallback;
            }
            InteractionMode::Grabbing {
                target: OverlayId::Wrist,
                ..
            } => {
                out.push(AppCommand::SaveConfigAsync);
                self.mode = fallback;
            }
            InteractionMode::Grabbing {
                target: OverlayId::Keyboard,
                scale,
                ..
            } if scale.is_some_and(|s| s.dirty) => {
                out.push(AppCommand::SaveConfigAsync);
                self.mode = fallback;
            }
            InteractionMode::SettingsInteracting { .. } => {
                if self.settings.slider_dirty {
                    out.push(AppCommand::SaveConfigAsync);
                }
                self.settings.slider_dirty = false;
                self.settings.active_slider = None;
                self.settings.hovered = None;
                self.settings.pressed = None;
                self.settings.dirty = true;
                self.mode = fallback;
            }
            InteractionMode::Grabbing {
                target: OverlayId::Settings,
                ..
            } => {
                if self.settings.slider_dirty {
                    out.push(AppCommand::SaveConfigAsync);
                    self.settings.slider_dirty = false;
                }
                self.mode = fallback;
            }
            InteractionMode::Grabbing { .. } => {
                self.mode = fallback;
            }
            InteractionMode::BarInteracting {
                dragging_opacity: true,
                ..
            } => {
                self.mode = fallback;
            }
            _ => {}
        }
    }
}
