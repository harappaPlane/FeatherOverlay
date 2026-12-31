use glam::Vec3;

use crate::commands::{CommandBuffer, emit_haptic};
use crate::math::{self, RayHit};
use crate::settings::{
    SettingsHitTarget, hit_test_settings, slider_ratio_from_uv, slider_row_rect_in_viewport,
};
use crate::types::{ControllerSample, FrameInput, Hand, HapticKind, LaserVisual, OverlayId};

use super::{AppState, InteractionMode};

pub(super) fn settings_laser(
    state: &AppState,
    hand: Hand,
    ctrl: &ControllerSample,
    input: &FrameInput,
    hit: Option<RayHit>,
) -> LaserVisual {
    let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
    math::compute_laser_visual(origin, dir, Vec3::from(input.hmd_pose.translation), hit)
}

impl AppState {
    pub(super) fn step_settings_hit(
        &mut self,
        hand: Hand,
        ctrl: &ControllerSample,
        hit: RayHit,
        trigger_rising: bool,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) -> LaserVisual {
        let monitor_count = self.monitor_layout.monitors.len();
        let prev_hovered = self.settings.hovered;
        let mut hovered = hit_test_settings(hit.uv, &self.settings, monitor_count, &self.config);
        let (mut pressed, mut dragging_slider) = match self.mode {
            InteractionMode::SettingsInteracting {
                hand: mode_hand,
                pressed,
                dragging_slider,
                ..
            } if mode_hand == hand => (pressed, dragging_slider),
            _ => (None, None),
        };
        let mut confirmed = false;
        if pressed.is_none() && dragging_slider.is_none() {
            self.step_settings_scroll(ctrl, input.dt_secs, monitor_count);
        }
        if pressed.is_none() && dragging_slider.is_none() && trigger_rising {
            if let Some(target) = hovered {
                match target {
                    SettingsHitTarget::GrabBar => {
                        self.settings.hovered = None;
                        self.settings.pressed = None;
                        self.settings.dirty = true;
                        self.pointer.scroll_accum = 0.0;
                        self.active_hand = hand;
                        self.start_grab(hand, OverlayId::Settings, ctrl, out);
                        emit_haptic(self, hand, HapticKind::ButtonConfirm, out);
                        return settings_laser(self, hand, ctrl, input, Some(hit));
                    }
                    SettingsHitTarget::Slider(id) => {
                        self.settings.active_slider = Some(id);
                        self.settings.slider_dirty = false;
                        dragging_slider = Some(id);
                        pressed = Some(target);
                        if let Some(row) = slider_row_rect_in_viewport(
                            id,
                            &self.settings,
                            monitor_count,
                            &self.config,
                        ) {
                            let ratio = slider_ratio_from_uv(hit.uv, row);
                            self.apply_settings_slider_live(id, ratio, out);
                        }
                    }
                    _ => pressed = Some(target),
                }
            }
        } else if let Some(action) = pressed {
            let released = !ctrl.trigger_value.is_finite()
                || ctrl.trigger_value <= self.config.input.trigger_release_threshold;
            if released {
                pressed = None;
                if hovered == Some(action) {
                    confirmed = true;
                    self.execute_settings_target(action, monitor_count, input, out);
                    if !self.settings.visible {
                        self.settings.hovered = None;
                        self.settings.pressed = None;
                        self.settings.dirty = true;
                        return LaserVisual::default();
                    }
                    hovered =
                        hit_test_settings(hit.uv, &self.settings, monitor_count, &self.config);
                    emit_haptic(self, hand, HapticKind::ButtonConfirm, out);
                }
            }
        }
        if !confirmed && prev_hovered != hovered && hovered.is_some() {
            emit_haptic(self, hand, HapticKind::HoverTick, out);
        }
        if self.settings.hovered != hovered || self.settings.pressed != pressed {
            self.settings.hovered = hovered;
            self.settings.pressed = pressed;
            self.settings.dirty = true;
        }
        self.mode = InteractionMode::SettingsInteracting {
            hand,
            hovered,
            pressed,
            dragging_slider,
        };
        settings_laser(self, hand, ctrl, input, Some(hit))
    }
}
