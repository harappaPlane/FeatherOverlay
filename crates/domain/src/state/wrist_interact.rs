use glam::Affine3A;

use crate::commands::{CommandBuffer, emit_haptic};
use crate::math::RayHit;
use crate::types::{ControllerSample, Hand, HapticKind, WristButtonAction};
use crate::wrist;

use super::wrist_actions::execute_wrist_action;
use super::{AppState, InteractionMode};

/// Processes pointer hover/click on the wrist watch overlay while isolating OS input.
/// Returns `true` when `ToggleWristHand` switched the active wrist hand this tick.
#[allow(clippy::too_many_arguments)]
pub(super) fn step_wrist_interaction(
    state: &mut AppState,
    opp_hand: Hand,
    hit: RayHit,
    ctrl: &ControllerSample,
    trigger_rising: bool,
    hmd_pose: Affine3A,
    now_ms: u64,
    out: &mut CommandBuffer,
) -> bool {
    let prev_hovered = state.wrist.hovered_btn;
    let mut hovered = wrist::hit_test_wrist(hit.uv, state.wrist.view);
    let mut pressed = match state.mode {
        InteractionMode::WristInteracting { pressed_btn, .. } => pressed_btn,
        _ => None,
    };
    let mut hand_switched = false;
    let mut confirmed = false;

    if pressed.is_none() && trigger_rising {
        pressed = hovered;
    } else if pressed.is_some() && !ctrl.trigger_value.is_finite() {
        pressed = None;
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(action) = pressed.take()
        && hovered == Some(action)
    {
        execute_wrist_action(state, opp_hand, action, hmd_pose, now_ms, out);
        confirmed = true;
        hand_switched = action == WristButtonAction::ToggleWristHand;
        if state.config.wrist.hand == opp_hand {
            state.wrist.hovered_btn = None;
            state.wrist.pressed_btn = None;
            state.wrist.dirty = true;
            state.mode = if state.desktop_visible {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            return hand_switched;
        }
        hovered = wrist::hit_test_wrist(hit.uv, state.wrist.view);
    }

    if !confirmed && prev_hovered != hovered && hovered.is_some() {
        emit_haptic(state, opp_hand, HapticKind::HoverTick, out);
    }
    if state.wrist.hovered_btn != hovered || state.wrist.pressed_btn != pressed {
        state.wrist.hovered_btn = hovered;
        state.wrist.pressed_btn = pressed;
        state.wrist.dirty = true;
    }
    state.mode = InteractionMode::WristInteracting {
        hand: opp_hand,
        hovered_btn: hovered,
        pressed_btn: pressed,
    };
    hand_switched
}
