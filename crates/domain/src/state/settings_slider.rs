use crate::commands::CommandBuffer;
use crate::settings::{SettingsHitTarget, slider_ratio_from_uv, slider_row_rect_in_viewport};
use crate::types::{FrameInput, LaserVisual};

use super::{AppState, InteractionMode};

impl AppState {
    pub(super) fn step_active_settings_slider(
        &mut self,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) -> LaserVisual {
        let InteractionMode::SettingsInteracting {
            hand,
            dragging_slider: Some(id),
            ..
        } = self.mode
        else {
            return LaserVisual::default();
        };
        let ctrl = *self.controller(input, hand);
        if !self.settings.visible || !ctrl.valid || !ctrl.actions_sampled {
            self.finish_settings_slider(out);
            return LaserVisual::default();
        }
        if crate::settings::is_setting_disabled(id, &self.config) {
            self.finish_settings_slider(out);
            return LaserVisual::default();
        }
        let released = !ctrl.trigger_value.is_finite()
            || ctrl.trigger_value <= self.config.input.trigger_release_threshold;
        if released {
            self.finish_settings_slider(out);
            return LaserVisual::default();
        }
        let monitor_count = self.monitor_layout.monitors.len();
        if let Some(hit) = self.raycast_settings_plane(hand, &ctrl)
            && let Some(row) =
                slider_row_rect_in_viewport(id, &self.settings, monitor_count, &self.config)
        {
            let ratio = slider_ratio_from_uv(hit.uv, row);
            self.apply_settings_slider_live(id, ratio, out);
            self.mode = InteractionMode::SettingsInteracting {
                hand,
                hovered: Some(SettingsHitTarget::Slider(id)),
                pressed: Some(SettingsHitTarget::Slider(id)),
                dragging_slider: Some(id),
            };
            return super::settings_interact::settings_laser(self, hand, &ctrl, input, Some(hit));
        }
        LaserVisual::default()
    }
}
