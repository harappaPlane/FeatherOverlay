use crate::math::RayHit;
use crate::types::{ControllerSample, Hand, OverlayId};

use super::{AppState, bar_step};

#[derive(Clone, Copy)]
pub(super) enum HitChoice {
    Bar(RayHit),
    Overlay(OverlayId, RayHit),
}

impl HitChoice {
    const fn distance(self) -> f32 {
        match self {
            Self::Bar(hit) | Self::Overlay(_, hit) => hit.distance,
        }
    }
}

pub(super) fn best_choice(
    state: &AppState,
    hand: Hand,
    ctrl: &ControllerSample,
) -> Option<HitChoice> {
    let bar = bar_step::raycast_desktop_bar_for_hand(state, hand, ctrl);
    let overlay = state.raycast_best(hand, ctrl);
    match (bar, overlay) {
        (Some((bar_hit, _)), Some((target, overlay_hit))) => {
            if target == OverlayId::Desktop
                || HitChoice::Bar(bar_hit).distance() <= overlay_hit.distance
            {
                Some(HitChoice::Bar(bar_hit))
            } else {
                Some(HitChoice::Overlay(target, overlay_hit))
            }
        }
        (Some((bar_hit, _)), None) => Some(HitChoice::Bar(bar_hit)),
        (None, Some((target, overlay_hit))) => Some(HitChoice::Overlay(target, overlay_hit)),
        (None, None) => None,
    }
}
