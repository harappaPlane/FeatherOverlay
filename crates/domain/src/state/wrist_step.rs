use glam::Vec3;

use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::KeyboardLayout;
use crate::math::{self, RayHit};
use crate::types::{DeviceRole, FrameInput, Hand, LaserVisual, OverlayId, WallClockKey};
use crate::wrist::{self, WRIST_ASPECT_RATIO};

use super::wrist_interact;
use super::{AppState, InteractionMode, wrist_grab};

pub(super) fn hand_role(hand: Hand) -> DeviceRole {
    match hand {
        Hand::Left => DeviceRole::LeftController,
        Hand::Right => DeviceRole::RightController,
    }
}

/// Updates wrist visibility, tracked-device transform, and returns opposite-hand hit if intersecting.
pub(super) fn update_wrist_and_raycast(
    state: &mut AppState,
    input: &FrameInput,
    wall_clock: Option<WallClockKey>,
    out: &mut CommandBuffer,
) -> Option<(Hand, RayHit)> {
    let wrist_hand = state.config.wrist.hand;
    let attached = state.controller(input, wrist_hand);
    let hmd_pos = glam::Vec3::from(input.hmd_pose.translation);

    let force_visible = matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            ..
        }
    );
    let (next_visible, wrist_world) = if attached.valid && state.config.wrist.enabled {
        let anchor = attached.wrist_anchor_pose();
        let world = wrist::wrist_world_transform(anchor, &state.config.wrist);
        let vis = force_visible
            || wrist::update_wrist_visibility(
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
            state.wrist.on_became_visible(input.now_ms);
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
    if let Some(toast) = input.incoming_toast {
        state.wrist.push_toast(toast, input.now_ms);
    }
    state.wrist.tick_timers(input.now_ms);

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

    if let Some(clock) = wall_clock
        && state.wrist.last_clock_key != Some(clock)
    {
        state.wrist.last_clock_key = Some(clock);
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
    let (origin, dir) = state.controller_ray_for(opp_hand, opp);
    let w = state.config.wrist.width_meters;
    let h = w / WRIST_ASPECT_RATIO;
    let hit = math::ray_intersect_overlay(origin, dir, world, w, h)?;
    if !wrist::is_wrist_opaque_uv(hit.uv, state.wrist.view) {
        return None;
    }
    Some((opp_hand, hit))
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
    if opp.valid && opp.grab_pressed && !state.prev_edges(opp_hand)[0] {
        wrist_grab::start_wrist_grab(state, opp_hand, &opp, input, out);
        return LaserVisual::default();
    }
    let kb_layout = KeyboardLayout::for_kind(state.config.keyboard.layout);
    state.keyboard.update_hover(kb_layout, None, out);
    let hand_switched = wrist_interact::step_wrist_interaction(
        state,
        opp_hand,
        hit,
        &opp,
        trigger_rising,
        input.hmd_pose,
        input.now_ms,
        out,
    );
    if hand_switched {
        return LaserVisual::default();
    }
    let (origin, dir) = state.controller_ray_for(opp_hand, &opp);
    math::compute_laser_visual(
        origin,
        dir,
        Vec3::from(input.hmd_pose.translation),
        Some(hit),
    )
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
