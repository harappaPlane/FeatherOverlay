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
}
