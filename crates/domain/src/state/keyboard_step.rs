use glam::Vec3;

use crate::commands::{CommandBuffer, emit_keyboard_haptic};
use crate::keyboard_layout::KeyKind;
use crate::math;
use crate::types::{FrameInput, Hand, HapticKind, LaserVisual};

use super::AppState;
use super::InteractionMode;
use super::helpers::hand_idx;
use super::hit_classify::{self, HandClosestHit};

/// Evaluates both hands independently for VR keyboard hover, press, and release.
///
/// Returns `(kb_lasers, kb_active)` per hand. Does not alter `state.active_hand`.
pub(super) fn step_keyboard_hands(
    state: &mut AppState,
    input: &FrameInput,
    closest_hits: [Option<HandClosestHit>; 2],
    non_kb_busy: [bool; 2],
    trigger_down: [bool; 2],
    trigger_rising: [bool; 2],
    out: &mut CommandBuffer,
) -> ([LaserVisual; 2], [bool; 2]) {
    let mut lasers = [LaserVisual::default(); 2];
    let mut kb_active = [false; 2];
    let layout_kind = state.config.keyboard.layout;
    let kb_layout = state.keyboard_layout();
    let hmd_pos = Vec3::from(input.hmd_pose.translation);
    let kb_ready = state.is_desktop_visible() && state.keyboard_visible;

    for hand in [Hand::Left, Hand::Right] {
        let hi = hand_idx(hand);
        let kb_hit = if kb_ready && !non_kb_busy[hi] {
            closest_hits[hi].and_then(HandClosestHit::keyboard_hit)
        } else {
            None
        };
        let Some(hit) = kb_hit else {
            if state.keyboard.pressed_keys[hi].is_some() {
                state
                    .keyboard
                    .release_key_for_hand_in_layout(hand, kb_layout, out);
            }
            state
                .keyboard
                .update_hover_for_hand(hand, kb_layout, None, out);
            continue;
        };

        kb_active[hi] = true;
        if let Some(pk) = state.keyboard.pressed_keys[hi] {
            if !trigger_down[hi] {
                state
                    .keyboard
                    .release_key_for_hand_in_layout(hand, kb_layout, out);
                state
                    .keyboard
                    .update_hover_for_hand(hand, kb_layout, Some(hit.uv), out);
            } else {
                let hovered_id = kb_layout.hit_test(hit.uv).map(|(id, _)| id);
                if hovered_id != Some(pk.key_idx) {
                    if state.keyboard.hovered_keys[hi] == Some(pk.key_idx) {
                        state.keyboard.hovered_keys[hi] = None;
                    }
                    state
                        .keyboard
                        .release_key_for_hand_in_layout(hand, kb_layout, out);
                    state
                        .keyboard
                        .update_hover_for_hand(hand, kb_layout, Some(hit.uv), out);
                }
            }
        } else {
            let prev_hovered = state.keyboard.hovered_keys[hi];
            state
                .keyboard
                .update_hover_for_hand(hand, kb_layout, Some(hit.uv), out);
            if prev_hovered != state.keyboard.hovered_keys[hi]
                && state.keyboard.hovered_keys[hi].is_some()
            {
                emit_keyboard_haptic(state, hand, HapticKind::KeyboardHoverTick, out);
            }
            if trigger_rising[hi] {
                state.close_popover();
                if let Some((_, key_def)) = kb_layout.hit_test(hit.uv) {
                    if key_def.kind == KeyKind::CloseKeyboard {
                        emit_keyboard_haptic(state, hand, HapticKind::KeyPress, out);
                        state.set_keyboard_visible(false, out);
                        let ctrl = state.controller(input, hand);
                        let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
                        lasers[hi] = math::compute_laser_visual(origin, dir, hmd_pos, Some(hit));
                        break;
                    }
                    state
                        .keyboard
                        .press_key_for_hand(hand, key_def, layout_kind, out);
                    state
                        .keyboard
                        .arm_repeat(hand, key_def, input.now_ms, &state.config.keyboard);
                    emit_keyboard_haptic(state, hand, HapticKind::KeyPress, out);
                }
            }
        }

        let ctrl = state.controller(input, hand);
        let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
        lasers[hi] = math::compute_laser_visual(origin, dir, hmd_pos, Some(hit));
    }

    if kb_ready {
        if let Some(rep_hand) =
            state
                .keyboard
                .tick_repeat(input.now_ms, &state.config.keyboard, out)
        {
            emit_keyboard_haptic(state, rep_hand, HapticKind::KeyRepeat, out);
        }
    } else {
        state.keyboard.clear_repeat();
    }

    (lasers, kb_active)
}

/// Fills passive laser visuals for any non-grabbing hand hitting an overlay, and computes
/// per-hand high-priority flags.
pub(super) fn finalize_lasers_and_high_priority(
    state: &AppState,
    input: &FrameInput,
    closest_hits: [Option<HandClosestHit>; 2],
    lasers: &mut [LaserVisual; 2],
) -> [bool; 2] {
    let hmd_pos = Vec3::from(input.hmd_pose.translation);
    let mut hp = [false; 2];
    for hand in [Hand::Left, Hand::Right] {
        let hi = hand_idx(hand);
        let is_grabbing_hand = matches!(
            state.mode,
            InteractionMode::Grabbing { hand: gh, .. } if gh == hand
        );
        let valid_hit = closest_hits[hi].filter(|&ch| hit_classify::is_hit_valid(state, hand, ch));
        if is_grabbing_hand || (closest_hits[hi].is_some() && valid_hit.is_none()) {
            lasers[hi] = LaserVisual::default();
        } else if !lasers[hi].visible
            && let Some(ch) = valid_hit
        {
            let ctrl = state.controller(input, hand);
            let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
            lasers[hi] = math::compute_laser_visual(origin, dir, hmd_pos, Some(ch.hit()));
        }
        let busy_mode = matches!(
            state.mode,
            InteractionMode::Hovering { hand: mh, .. }
            | InteractionMode::ClickingOrDragging { hand: mh, .. }
            | InteractionMode::Grabbing { hand: mh, .. }
            | InteractionMode::WristInteracting { hand: mh, .. }
            | InteractionMode::BarInteracting { hand: mh, .. }
            | InteractionMode::SettingsInteracting { hand: mh, .. }
            | InteractionMode::MonitorRadial { hand: mh, .. } if mh == hand
        );
        hp[hi] = lasers[hi].visible
            || valid_hit.is_some()
            || busy_mode
            || state.wrist.scroll_drag.is_some_and(|d| d.hand == hand)
            || state.keyboard.pressed_keys[hi].is_some();
    }
    hp
}
