use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::math;
use crate::settings::{
    SETTINGS_DEFAULT_WIDTH_METERS, SETTINGS_SPAWN_DISTANCE_METERS, max_scroll_offset,
};
use crate::types::OverlayId;

use super::{AppState, InteractionMode};

impl AppState {
    /// Updates theme/blocked-app counts, clamping scroll and marking redraw only on change.
    pub fn sync_settings_counts(&mut self, theme_count: usize, blocked_apps_count: usize) {
        let counts_changed = theme_count != self.settings.theme_count
            || blocked_apps_count != self.settings.blocked_apps_count;
        self.settings.theme_count = theme_count;
        self.settings.blocked_apps_count = blocked_apps_count;
        let max = max_scroll_offset(
            self.settings.active_category,
            theme_count,
            self.monitor_layout.monitors.len(),
            blocked_apps_count,
            &self.config,
        );
        let old = self.settings.scroll_offset;
        let next = if old.is_finite() {
            old.clamp(0.0, max)
        } else {
            0.0
        };
        let scroll_changed = !old.is_finite() || (next - old).abs() > 1e-5;
        self.settings.scroll_offset = next;
        if counts_changed || scroll_changed {
            self.settings.dirty = true;
        }
    }

    #[must_use]
    pub const fn is_settings_panel_visible(&self) -> bool {
        self.settings.visible
    }

    pub(crate) fn toggle_settings(&mut self, hmd_pose: Affine3A, out: &mut CommandBuffer) {
        self.set_settings_visible(!self.settings.visible, hmd_pose, out);
    }

    pub(crate) fn set_settings_visible(
        &mut self,
        visible: bool,
        hmd_pose: Affine3A,
        out: &mut CommandBuffer,
    ) {
        if visible == self.settings.visible {
            return;
        }
        if visible {
            if !self.settings.has_pose {
                self.settings.pose = math::hmd_front_pose(hmd_pose, SETTINGS_SPAWN_DISTANCE_METERS);
                self.settings.has_pose = true;
                self.settings.width_meters = SETTINGS_DEFAULT_WIDTH_METERS;
            }
            self.settings.visible = true;
            out.push(AppCommand::SetOverlayTransform {
                target: OverlayId::Settings,
                transform: self.settings.pose,
            });
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Settings,
                width_meters: self.settings.width_meters,
            });
            self.settings.pending_show = true;
            self.settings.dirty = true;
            self.wrist.dirty = true;
        } else {
            if self.settings.slider_dirty {
                out.push(AppCommand::SaveConfigAsync);
                self.settings.slider_dirty = false;
            }
            self.settings.visible = false;
            self.settings.pending_show = false;
            self.settings.hovered = None;
            self.settings.pressed = None;
            self.settings.active_slider = None;
            if matches!(
                self.mode,
                InteractionMode::SettingsInteracting { .. }
                    | InteractionMode::Grabbing {
                        target: OverlayId::Settings,
                        ..
                    }
            ) {
                self.mode = if self.is_desktop_visible() {
                    InteractionMode::Idle
                } else {
                    InteractionMode::Hidden
                };
            }
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::Settings,
                visible: false,
            });
            self.wrist.dirty = true;
        }
    }

    pub(crate) fn flush_settings_redraw(&mut self, out: &mut CommandBuffer) {
        if self.settings.visible && self.settings.dirty {
            self.settings.dirty = false;
            out.push(AppCommand::RedrawSettings);
        }
        if self.settings.pending_show {
            self.settings.pending_show = false;
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::Settings,
                visible: true,
            });
        }
    }

    pub(crate) fn clear_settings_interaction(&mut self) {
        if matches!(
            self.mode,
            InteractionMode::SettingsInteracting { .. }
                | InteractionMode::Grabbing {
                    target: OverlayId::Settings,
                    ..
                }
        ) {
            return;
        }
        if self.settings.hovered.is_some()
            || self.settings.pressed.is_some()
            || self.settings.active_slider.is_some()
        {
            self.settings.hovered = None;
            self.settings.pressed = None;
            self.settings.active_slider = None;
            self.settings.dirty = true;
        }
    }
}
