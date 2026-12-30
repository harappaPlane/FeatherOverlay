use crate::types::{ControllerSample, Hand};

use super::helpers::{hand_idx, sample_ready};
use super::{AppState, InteractionMode};

impl AppState {
    /// Returns `true` when the active hand is mid-interaction and must not lose focus.
    #[must_use]
    pub(super) const fn active_hand_busy(&self) -> bool {
        self.wrist.scroll_drag.is_some()
            || matches!(
                self.mode,
                InteractionMode::Grabbing { .. }
                    | InteractionMode::ClickingOrDragging { .. }
                    | InteractionMode::BarInteracting {
                        dragging_opacity: true,
                        ..
                    }
                    | InteractionMode::BarInteracting {
                        pressed: Some(_),
                        ..
                    }
                    | InteractionMode::WristInteracting {
                        pressed_btn: Some(_),
                        ..
                    }
                    | InteractionMode::MonitorRadial { .. }
            )
    }

    /// True only on a sampled grab transition from up to down without pending rearm.
    #[must_use]
    pub(super) fn grab_rising(&self, hand: Hand, ctrl: &ControllerSample) -> bool {
        let idx = hand_idx(hand);
        sample_ready(ctrl)
            && self.prev_actions_sampled[idx]
            && !self.grab_rearm[idx]
            && ctrl.grab_pressed
            && !self.prev_edges(hand)[0]
    }

    /// Updates per-hand sampling and tracking-loss rearm latches at the end of a tick.
    pub(super) fn update_input_latches(
        &mut self,
        input: &crate::types::FrameInput,
        cur_trigger_down: [bool; 2],
    ) {
        let prev_grab = [self.prev_left[0], self.prev_right[0]];
        for (idx, ctrl) in [&input.left, &input.right].into_iter().enumerate() {
            if !ctrl.valid {
                if self.prev_trigger_down[idx] {
                    self.trigger_rearm[idx] = true;
                }
                if prev_grab[idx] {
                    self.grab_rearm[idx] = true;
                }
                if !ctrl.actions_sampled {
                    self.prev_actions_sampled[idx] = false;
                }
            } else {
                if ctrl.actions_sampled {
                    if !ctrl.trigger_value.is_finite() {
                        if self.prev_trigger_down[idx] {
                            self.trigger_rearm[idx] = true;
                        }
                    } else if !cur_trigger_down[idx] {
                        self.trigger_rearm[idx] = false;
                    }
                    if !ctrl.grab_pressed {
                        self.grab_rearm[idx] = false;
                    }
                }
                self.prev_actions_sampled[idx] = ctrl.actions_sampled;
            }
        }
    }
}
