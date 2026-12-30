use crate::commands::{AppCommand, CommandBuffer};
use crate::settings::{
    SettingsHitTarget, apply_initial_monitor, apply_setting_segment, apply_setting_toggle,
    max_scroll_offset, reset_category,
};
use crate::types::{ControllerSample, FrameInput};

use super::{AppState, InteractionMode};

impl AppState {
    pub(super) fn step_settings_scroll(
        &mut self,
        ctrl: &ControllerSample,
        dt_secs: f32,
        monitor_count: usize,
    ) {
        let stick_y = ctrl.stick.y;
        let dz = self.config.input.stick_deadzone;
        if !stick_y.is_finite()
            || !dz.is_finite()
            || !dt_secs.is_finite()
            || dt_secs <= 0.0
            || stick_y.abs() <= dz
        {
            return;
        }
        let max = max_scroll_offset(
            self.settings.active_category,
            self.settings.theme_count,
            monitor_count,
            self.settings.blocked_apps_count,
            &self.config,
        );
        let effective = stick_y - dz.copysign(stick_y);
        let delta = -effective * 480.0 * dt_secs;
        if !delta.is_finite() {
            return;
        }
        let old = self.settings.scroll_offset;
        let base = if old.is_finite() { old } else { 0.0 };
        let next = (base + delta).clamp(0.0, max.max(0.0));
        if (next - old).abs() > 1e-5 {
            self.settings.scroll_offset = next;
            self.settings.dirty = true;
        }
    }

    pub(super) fn finish_settings_slider(&mut self, out: &mut CommandBuffer) {
        if self.settings.slider_dirty {
            out.push(AppCommand::SaveConfigAsync);
        }
        self.settings.slider_dirty = false;
        self.settings.active_slider = None;
        self.settings.hovered = None;
        self.settings.pressed = None;
        self.settings.dirty = true;
        self.mode = if self.is_desktop_visible() || self.settings.visible {
            InteractionMode::Idle
        } else {
            InteractionMode::Hidden
        };
    }

    pub(super) fn execute_settings_target(
        &mut self,
        target: SettingsHitTarget,
        monitor_count: usize,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) {
        match target {
            SettingsHitTarget::Category(cat) => {
                if self.settings.active_category != cat {
                    self.settings.active_category = cat;
                    self.settings.scroll_offset = 0.0;
                }
                self.settings.dirty = true;
            }
            SettingsHitTarget::ThemeTile(index) => {
                out.push(AppCommand::SelectTheme { index });
                self.settings.dirty = true;
            }
            SettingsHitTarget::MonitorTile(index) => {
                if apply_initial_monitor(index, monitor_count, &mut self.config) {
                    out.push(AppCommand::SaveConfigAsync);
                }
                self.settings.dirty = true;
            }
            SettingsHitTarget::Toggle(id) => {
                let prev_layout = self.config.keyboard.layout;
                let flags = apply_setting_toggle(id, &mut self.config);
                self.apply_setting_change_flags(flags, prev_layout, out);
                if flags.changed {
                    out.push(AppCommand::SaveConfigAsync);
                    self.settings.dirty = true;
                }
            }
            SettingsHitTarget::Segment(id, idx) => {
                let prev_layout = self.config.keyboard.layout;
                let flags = apply_setting_segment(id, idx, &mut self.config);
                self.apply_setting_change_flags(flags, prev_layout, out);
                if flags.changed {
                    out.push(AppCommand::SaveConfigAsync);
                    self.settings.dirty = true;
                }
            }
            SettingsHitTarget::Slider(_) => {
                self.settings.dirty = true;
            }
            SettingsHitTarget::UnblockApp(index) => {
                out.push(AppCommand::UnblockNotificationApp { index });
                self.settings.dirty = true;
            }
            SettingsHitTarget::ResetCategory(cat) => {
                let prev_layout = self.config.keyboard.layout;
                let flags = reset_category(cat, &mut self.config);
                self.apply_setting_change_flags(flags, prev_layout, out);
                if flags.changed {
                    out.push(AppCommand::SaveConfigAsync);
                    self.settings.dirty = true;
                }
            }
            SettingsHitTarget::CloseButton => {
                self.set_settings_visible(false, input.hmd_pose, out);
            }
            SettingsHitTarget::GrabBar => {}
        }
    }
}
