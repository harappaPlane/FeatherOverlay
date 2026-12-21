use crate::math::RayHit;
use crate::types::{ControllerSample, Hand, OverlayId, WindowId};

use super::AppState;

#[derive(Clone, Copy)]
pub(super) enum HitChoice {
    Bar(WindowId, RayHit),
    Overlay(OverlayId, RayHit),
}

pub(super) fn best_choice(
    state: &AppState,
    hand: Hand,
    ctrl: &ControllerSample,
) -> Option<HitChoice> {
    let bar = state.raycast_desktop_bar_opaque(hand, ctrl);
    let overlay = state.raycast_best(hand, ctrl);
    match (bar, overlay) {
        (Some((win_id, bar_hit)), Some((target, overlay_hit))) => {
            if target == OverlayId::Desktop(win_id) || bar_hit.distance <= overlay_hit.distance {
                Some(HitChoice::Bar(win_id, bar_hit))
            } else {
                Some(HitChoice::Overlay(target, overlay_hit))
            }
        }
        (Some((win_id, bar_hit)), None) => Some(HitChoice::Bar(win_id, bar_hit)),
        (None, Some((target, overlay_hit))) => Some(HitChoice::Overlay(target, overlay_hit)),
        (None, None) => None,
    }
}
