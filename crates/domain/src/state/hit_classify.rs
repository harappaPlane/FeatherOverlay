use crate::desktop_bar::is_desktop_bar_opaque_uv;
use crate::math::RayHit;
use crate::types::{FrameInput, Hand, OverlayId, WindowId};

use super::helpers::hand_idx;
use super::{AppState, InteractionMode};

#[derive(Clone, Copy)]
pub(super) enum HandClosestHit {
    Keyboard(RayHit),
    Wrist(RayHit),
    Bar(WindowId, RayHit),
    Desktop(WindowId, RayHit),
    Settings(RayHit),
}

impl HandClosestHit {
    pub(super) const fn hit(self) -> RayHit {
        match self {
            Self::Keyboard(h)
            | Self::Wrist(h)
            | Self::Bar(_, h)
            | Self::Desktop(_, h)
            | Self::Settings(h) => h,
        }
    }

    pub(super) const fn keyboard_hit(self) -> Option<RayHit> {
        match self {
            Self::Keyboard(h) => Some(h),
            _ => None,
        }
    }
}

/// Re-validates a pre-action closest hit against post-action state to avoid 1-frame ghost lasers.
pub(super) fn is_hit_valid(state: &AppState, hand: Hand, ch: HandClosestHit) -> bool {
    match ch {
        HandClosestHit::Keyboard(_) => state.desktop_visible && state.keyboard_visible,
        HandClosestHit::Desktop(wid, _) => {
            state.desktop_visible && state.window(wid).is_some_and(|w| !w.locked)
        }
        HandClosestHit::Bar(wid, hit) => {
            state.desktop_visible
                && state.window(wid).is_some_and(|win| {
                    let settings_open = !win.locked && state.is_settings_open(wid);
                    is_desktop_bar_opaque_uv(
                        hit.uv,
                        settings_open,
                        state.monitor_layout.monitors.len(),
                    )
                })
        }
        HandClosestHit::Wrist(_) => state.wrist.visible && hand == state.config.wrist.hand.other(),
        HandClosestHit::Settings(_) => state.settings.visible,
    }
}

pub(super) fn non_keyboard_busy_hands(state: &AppState) -> [bool; 2] {
    let mut busy = [false; 2];
    if let Some(drag) = state.wrist.scroll_drag {
        busy[hand_idx(drag.hand)] = true;
    }
    match state.mode {
        InteractionMode::ClickingOrDragging { hand, .. }
        | InteractionMode::Grabbing { hand, .. }
        | InteractionMode::MonitorRadial { hand, .. }
        | InteractionMode::BarInteracting {
            hand,
            dragging_opacity: true,
            ..
        }
        | InteractionMode::BarInteracting {
            hand,
            pressed: Some(_),
            ..
        }
        | InteractionMode::WristInteracting {
            hand,
            pressed_btn: Some(_),
            ..
        }
        | InteractionMode::SettingsInteracting {
            hand,
            pressed: Some(_),
            ..
        }
        | InteractionMode::SettingsInteracting {
            hand,
            dragging_slider: Some(_),
            ..
        } => busy[hand_idx(hand)] = true,
        _ => {}
    }
    busy
}

pub(super) fn closest_hit_for_hand(
    state: &AppState,
    hand: Hand,
    input: &FrameInput,
    wrist_hit: Option<(Hand, OverlayId, RayHit)>,
) -> Option<HandClosestHit> {
    let ctrl = state.controller(input, hand);
    if !ctrl.valid {
        return None;
    }
    let mut best: Option<(HandClosestHit, f32)> = None;
    let consider = |best: &mut Option<(HandClosestHit, f32)>, cand: HandClosestHit, d: f32| {
        if best.is_none_or(|(_, prev)| d < prev) {
            *best = Some((cand, d));
        }
    };

    if state.desktop_visible
        && let Some((wid, bar_hit)) = state.raycast_desktop_bar_opaque(hand, ctrl)
    {
        consider(
            &mut best,
            HandClosestHit::Bar(wid, bar_hit),
            bar_hit.distance,
        );
    }
    if let Some((target, ov_hit)) = state.raycast_best(hand, ctrl) {
        match target {
            OverlayId::Keyboard if state.desktop_visible => {
                consider(&mut best, HandClosestHit::Keyboard(ov_hit), ov_hit.distance);
            }
            OverlayId::Desktop(wid) => {
                let bar_same =
                    matches!(best, Some((HandClosestHit::Bar(bwid, _), _)) if bwid == wid);
                if !bar_same {
                    consider(
                        &mut best,
                        HandClosestHit::Desktop(wid, ov_hit),
                        ov_hit.distance,
                    );
                }
            }
            OverlayId::Settings => {
                consider(&mut best, HandClosestHit::Settings(ov_hit), ov_hit.distance);
            }
            _ => {}
        }
    }
    if let Some((wh, _, w_hit)) = wrist_hit
        && wh == hand
    {
        let kb_closer = matches!(
            best,
            Some((HandClosestHit::Keyboard(_), d)) if d < w_hit.distance
        );
        if !kb_closer {
            return Some(HandClosestHit::Wrist(w_hit));
        }
    }
    best.map(|(c, _)| c)
}
