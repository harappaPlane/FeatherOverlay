use crate::commands::CommandBuffer;
use crate::math::RayHit;
use crate::types::{FrameInput, Hand, LaserVisual, OverlayId};

use super::helpers::hand_idx;
use super::hit_classify::HandClosestHit;
use super::{AppState, InteractionMode, bar_drag, bar_radial, wrist_drag_scroll, wrist_grab};

impl AppState {
    pub(super) fn active_modal_hand(&self) -> Option<Hand> {
        if let Some(drag) = self.wrist.scroll_drag {
            return Some(drag.hand);
        }
        match self.mode {
            InteractionMode::ClickingOrDragging { hand, .. }
            | InteractionMode::MonitorRadial { hand, .. }
            | InteractionMode::BarInteracting {
                hand,
                dragging_opacity: true,
                ..
            }
            | InteractionMode::SettingsInteracting {
                hand,
                dragging_slider: Some(_),
                ..
            } => Some(hand),
            _ => None,
        }
    }

    pub(super) fn step_active_modal(
        &mut self,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) -> (LaserVisual, bool) {
        if matches!(self.mode, InteractionMode::ClickingOrDragging { .. }) {
            (self.step_active_click(input, out), false)
        } else if matches!(
            self.mode,
            InteractionMode::BarInteracting {
                dragging_opacity: true,
                ..
            }
        ) {
            (bar_drag::step_active_opacity_drag(self, input, out), false)
        } else if matches!(self.mode, InteractionMode::MonitorRadial { .. }) {
            (bar_radial::step_monitor_radial(self, input, out), false)
        } else if matches!(
            self.mode,
            InteractionMode::SettingsInteracting {
                dragging_slider: Some(_),
                ..
            }
        ) {
            (self.step_active_settings_slider(input, out), false)
        } else {
            wrist_drag_scroll::step_active_scroll_drag(self, input, out)
        }
    }

    pub(super) fn try_start_any_grab(
        &mut self,
        input: &FrameInput,
        wrist_hit: Option<(Hand, OverlayId, RayHit)>,
        closest_hits: [Option<HandClosestHit>; 2],
        out: &mut CommandBuffer,
    ) -> bool {
        if let Some((opp_hand, _, _)) = wrist_hit {
            let is_wrist = matches!(
                closest_hits[hand_idx(opp_hand)],
                Some(HandClosestHit::Wrist(_))
            );
            if is_wrist && (self.active_hand == opp_hand || !self.active_hand_busy()) {
                let opp = *self.controller(input, opp_hand);
                if self.hands.grab_rising(opp_hand, &opp) {
                    self.active_hand = opp_hand;
                    wrist_grab::start_wrist_grab(self, opp_hand, &opp, input, out);
                    return true;
                }
            }
        }
        if self.is_desktop_visible() || self.settings.visible {
            let _ = self.try_start_overlay_grab(input, out);
        }
        false
    }
}
