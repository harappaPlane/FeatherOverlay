use crate::types::{ControllerSample, Hand};

use super::helpers::{hand_idx, sample_ready};
use super::{AppState, InteractionMode};

impl AppState {
    /// Returns `true` when the active hand is mid-interaction and must not lose focus.
    #[must_use]
    pub(super) const fn active_hand_busy(&self) -> bool {
        matches!(
            self.mode,
            InteractionMode::Grabbing { .. }
                | InteractionMode::ClickingOrDragging { .. }
                | InteractionMode::BarInteracting {
                    dragging_opacity: true,
                    ..
                }
                | InteractionMode::WristInteracting {
                    pressed_btn: Some(_),
                    ..
                }
        )
    }

    /// True only on a sampled grab transition from up to down with a valid previous frame.
    #[must_use]
    pub(super) fn grab_rising(&self, hand: Hand, ctrl: &ControllerSample) -> bool {
        sample_ready(ctrl)
            && self.prev_sample_ready[hand_idx(hand)]
            && ctrl.grab_pressed
            && !self.prev_edges(hand)[0]
    }
}
