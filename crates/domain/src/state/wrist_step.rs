use glam::{Affine3A, Vec3};

use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::KeyboardLayout;
use crate::math::{self, RayHit};
use crate::types::{ControllerSample, DeviceRole, FrameInput, Hand, LaserVisual, OverlayId};
use crate::wrist::{self, WRIST_ASPECT_RATIO};

use super::wrist_actions::execute_wrist_action;
use super::{AppState, InteractionMode};

fn hand_role(hand: Hand) -> DeviceRole {
    match hand {
        Hand::Left => DeviceRole::LeftController,
        Hand::Right => DeviceRole::RightController,
    }
}

/// Updates wrist visibility, tracked-device transform, and returns opposite-hand hit if intersecting.
pub(super) fn update_wrist_and_raycast(
    state: &mut AppState,
    input: &FrameInput,
    wall_clock_sec: Option<u64>,
    out: &mut CommandBuffer,
) -> Option<(Hand, RayHit)> {
    let wrist_hand = state.config.wrist.hand;
    let attached = state.controller(input, wrist_hand);
    let hmd_pos = glam::Vec3::from(input.hmd_pose.translation);

    let (next_visible, wrist_world) = if attached.valid && state.config.wrist.enabled {
        let anchor = attached.wrist_anchor_pose();
        let world = wrist::wrist_world_transform(anchor, &state.config.wrist);
        let vis = wrist::update_wrist_visibility(
            state.wrist.visible,
            world,
            hmd_pos,
            &state.config.wrist,
        );
        (vis, Some(world))
    } else {
        (false, None)
    };

    if next_visible != state.wrist.visible {
        state.wrist.visible = next_visible;
        if next_visible {
            state.wrist.pending_show = true;
            state.wrist.dirty = true;
            state.wrist.last_rel_transform = None;
            state.wrist.last_width_meters = None;
        } else {
            state.wrist.pending_show = false;
            state.wrist.hovered_btn = None;
            state.wrist.pressed_btn = None;
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::Wrist,
                visible: false,
            });
        }
    }

    if !next_visible {
        return None;
    }

    let rel = wrist::wrist_relative_transform(&state.config.wrist);
    if state.wrist.last_rel_transform != Some(rel) || state.wrist.last_hand != Some(wrist_hand) {
        state.wrist.last_rel_transform = Some(rel);
        state.wrist.last_hand = Some(wrist_hand);
        out.push(AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::Wrist,
            role: hand_role(wrist_hand),
            transform: rel,
        });
        state.wrist.dirty = true;
    }

    let width = state.config.wrist.width_meters;
    if state
        .wrist
        .last_width_meters
        .is_none_or(|prev| (prev - width).abs() > 1e-5)
    {
        state.wrist.last_width_meters = Some(width);
        out.push(AppCommand::SetOverlayWidth {
            target: OverlayId::Wrist,
            width_meters: width,
        });
    }

    if let Some(sec) = wall_clock_sec
        && state.wrist.last_clock_sec != Some(sec)
    {
        state.wrist.last_clock_sec = Some(sec);
        state.wrist.dirty = true;
    }
    if wrist::batteries_changed(&state.wrist.last_batteries, &input.batteries) {
        state.wrist.last_batteries = input.batteries;
        state.wrist.dirty = true;
    }

    let opp_hand = wrist_hand.other();
    let opp = state.controller(input, opp_hand);
    if !opp.valid {
        return None;
    }
    let world = wrist_world?;
    let (origin, dir) = math::controller_ray(opp.pose);
    let w = state.config.wrist.width_meters;
    let h = w / WRIST_ASPECT_RATIO;
    math::ray_intersect_overlay(origin, dir, world, w, h).map(|hit| (opp_hand, hit))
}

/// Handles a wrist hit tick: clears keyboard hover, steps wrist interaction, and computes laser.
pub(super) fn step_wrist_hit(
    state: &mut AppState,
    opp_hand: Hand,
    hit: RayHit,
    input: &FrameInput,
    trigger_rising: bool,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let opp = *state.controller(input, opp_hand);
    state.pointer.scroll_accum = 0.0;
    let kb_layout = KeyboardLayout::for_kind(state.config.keyboard.layout);
    state.keyboard.update_hover(kb_layout, None, out);
    step_wrist_interaction(
        state,
        opp_hand,
        hit,
        &opp,
        trigger_rising,
        input.hmd_pose,
        out,
    );
    let (origin, dir) = math::controller_ray(opp.pose);
    math::compute_laser_visual(
        origin,
        dir,
        Vec3::from(input.hmd_pose.translation),
        Some(hit),
    )
}

/// Processes pointer hover/click on the wrist watch overlay while isolating OS input.
fn step_wrist_interaction(
    state: &mut AppState,
    opp_hand: Hand,
    hit: RayHit,
    ctrl: &ControllerSample,
    trigger_rising: bool,
    hmd_pose: Affine3A,
    out: &mut CommandBuffer,
) {
    let mut hovered = wrist::hit_test_wrist_button(hit.uv, state.wrist.quick_settings_open);
    let mut pressed = match state.mode {
        InteractionMode::WristInteracting { pressed_btn, .. } => pressed_btn,
        _ => None,
    };

    if pressed.is_none() && trigger_rising {
        pressed = hovered;
    } else if pressed.is_some() && !ctrl.trigger_value.is_finite() {
        pressed = None;
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(action) = pressed.take()
        && hovered == Some(action)
    {
        execute_wrist_action(state, action, hmd_pose, out);
        if state.config.wrist.hand == opp_hand {
            state.wrist.hovered_btn = None;
            state.wrist.pressed_btn = None;
            state.wrist.dirty = true;
            state.mode = if state.desktop_visible {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            return;
        }
        hovered = wrist::hit_test_wrist_button(hit.uv, state.wrist.quick_settings_open);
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
}

/// Clears residual hover/press state when wrist interaction is not active this tick.
pub(super) fn clear_wrist_interaction(state: &mut AppState) {
    if state.wrist.hovered_btn.is_some() || state.wrist.pressed_btn.is_some() {
        state.wrist.hovered_btn = None;
        state.wrist.pressed_btn = None;
        state.wrist.dirty = true;
    }
}

/// Flushes a pending `RedrawWristUi` command when wrist state is dirty and visible.
pub(super) fn flush_wrist_redraw(state: &mut AppState, out: &mut CommandBuffer) {
    if state.wrist.visible && state.wrist.dirty {
        state.wrist.dirty = false;
        out.push(AppCommand::RedrawWristUi);
    }
    if state.wrist.visible && state.wrist.pending_show {
        state.wrist.pending_show = false;
        out.push(AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: true,
        });
    }
}
