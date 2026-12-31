use glam::{Vec2, Vec3};

use crate::commands::{CommandBuffer, emit_haptic};
use crate::math::{self, RayHit};
use crate::types::{FrameInput, Hand, HapticKind, LaserVisual, OverlayId};
use crate::wrist::{self, WristScrollDrag};

use super::{AppState, InteractionMode, wrist_satellites};

const STEP_EPSILON: f32 = 1e-4;

/// Starts a trigger drag-to-scroll gesture anchored at `uv_y` on `target`.
pub(super) fn start_scroll_drag(state: &mut AppState, hand: Hand, target: OverlayId, uv_y: f32) {
    if !uv_y.is_finite() {
        return;
    }
    let (_, ph) = wrist::satellite_dimensions_px(target);
    let anchor_px_y = uv_y * ph as f32;
    state.wrist.scroll_drag = Some(WristScrollDrag {
        hand,
        target,
        anchor_px_y,
        dragged: false,
    });
    state.wrist.toast_scroll_accum = 0.0;
    state.wrist.battery_scroll_accum = 0.0;
    if state.wrist.toast_hovered.take().is_some() | state.wrist.toast_pressed.take().is_some() {
        state.wrist.toast_dirty = true;
    }
}

const fn satellite_index(target: OverlayId) -> Option<usize> {
    match target {
        OverlayId::WristBattery => Some(1),
        OverlayId::WristToast => Some(2),
        _ => None,
    }
}

fn cancel_drag(state: &mut AppState) -> (LaserVisual, bool) {
    state.wrist.scroll_drag = None;
    state.mode = if state.is_desktop_visible() {
        InteractionMode::Idle
    } else {
        InteractionMode::Hidden
    };
    (LaserVisual::default(), false)
}

fn drag_input_valid(
    state: &AppState,
    input: &FrameInput,
    drag: WristScrollDrag,
    sat_idx: usize,
) -> bool {
    let wrist_hand = state.config.wrist.hand;
    if !state.wrist.visible
        || !wrist_satellites::sat_interactive(state, sat_idx)
        || drag.hand != wrist_hand.other()
    {
        return false;
    }
    let attached = state.controller(input, wrist_hand);
    if !attached.valid {
        return false;
    }
    let ctrl = state.controller(input, drag.hand);
    ctrl.valid
        && ctrl.actions_sampled
        && ctrl.trigger_value.is_finite()
        && ctrl.trigger_value > state.config.input.trigger_release_threshold
}

fn apply_scroll_steps(state: &mut AppState, target: OverlayId, steps: i32) -> (bool, bool) {
    let at_end = |row: usize, max: usize| (steps < 0 && row == 0) || (steps > 0 && row >= max);
    match target {
        OverlayId::WristToast => {
            let changed = state.wrist.toast_list.scroll_by(steps);
            if changed {
                state.wrist.toast_dirty = true;
            }
            let list = &state.wrist.toast_list;
            (changed, at_end(list.scroll_row(), list.max_scroll()))
        }
        OverlayId::WristBattery => {
            let prev = state.wrist.battery_scroll_row;
            let max = state.wrist.battery_max_scroll_row();
            let next = if steps < 0 {
                prev.saturating_sub(steps.unsigned_abs() as usize)
            } else {
                prev.saturating_add(steps as usize).min(max)
            };
            let changed = next != prev;
            if changed {
                state.wrist.battery_scroll_row = next;
                state.wrist.battery_dirty = true;
            }
            (changed, at_end(next, max))
        }
        _ => (false, true),
    }
}

/// Advances an active trigger drag-to-scroll gesture and returns `(laser, active)`.
pub(super) fn step_active_scroll_drag(
    state: &mut AppState,
    input: &FrameInput,
    out: &mut CommandBuffer,
) -> (LaserVisual, bool) {
    let Some(mut drag) = state.wrist.scroll_drag else {
        return (LaserVisual::default(), false);
    };
    let Some(sat_idx) = satellite_index(drag.target) else {
        return cancel_drag(state);
    };
    if !drag_input_valid(state, input, drag, sat_idx) {
        return cancel_drag(state);
    }
    state.wrist.hovered_surface = Some(drag.target);
    state.mode = InteractionMode::WristInteracting {
        hand: drag.hand,
        hovered_btn: None,
        pressed_btn: None,
    };

    let wrist_hand = state.config.wrist.hand;
    let attached = *state.controller(input, wrist_hand);
    let ctrl = *state.controller(input, drag.hand);
    let anchor = attached.wrist_anchor_pose();
    let wrist_world = wrist::wrist_world_transform(anchor, &state.config.wrist);
    let wrist_width = state.config.wrist.width_meters;
    let eased = wrist_satellites::sat_eased(state, sat_idx);
    let sat_world = wrist::satellite_world_transform(wrist_world, drag.target, wrist_width, eased);
    let (origin, dir) = state.hands.controller_ray_for(drag.hand, &ctrl);
    let Some((distance, local_xy_m, world_point, world_normal)) =
        math::ray_intersect_plane(origin, dir, sat_world)
    else {
        state.wrist.scroll_drag = Some(drag);
        return (LaserVisual::default(), true);
    };

    let (pw, ph) = wrist::satellite_dimensions_px(drag.target);
    let sw = wrist::satellite_width_meters(drag.target, wrist_width);
    let sh = sw * ph as f32 / pw as f32;
    let valid_geom = sw.is_finite() && sw > 1e-6 && sh.is_finite() && sh > 1e-6;
    if !valid_geom || !local_xy_m.x.is_finite() || !local_xy_m.y.is_finite() {
        state.wrist.scroll_drag = Some(drag);
        return (LaserVisual::default(), true);
    }
    let (u, v) = ((local_xy_m.x / sw) + 0.5, 0.5 - (local_xy_m.y / sh));
    let current_px_y = v * ph as f32;
    let delta_px = drag.anchor_px_y - current_px_y;
    if !u.is_finite() || !current_px_y.is_finite() || !delta_px.is_finite() {
        if current_px_y.is_finite() {
            drag.anchor_px_y = current_px_y;
        }
        state.wrist.scroll_drag = Some(drag);
        return (LaserVisual::default(), true);
    }
    if delta_px.abs() >= wrist::WRIST_DRAG_SCROLL_DEADZONE_PX {
        drag.dragged = true;
    }
    let raw_steps = (delta_px / wrist::WRIST_DRAG_SCROLL_STEP_PX).clamp(-16.0, 16.0);
    let steps = (raw_steps + raw_steps.signum() * STEP_EPSILON)
        .clamp(-16.0, 16.0)
        .trunc() as i32;
    if steps != 0 {
        let (changed, at_limit) = apply_scroll_steps(state, drag.target, steps);
        if changed {
            drag.anchor_px_y = if at_limit {
                current_px_y
            } else {
                drag.anchor_px_y - (steps as f32) * wrist::WRIST_DRAG_SCROLL_STEP_PX
            };
            drag.dragged = true;
            emit_haptic(state, drag.hand, HapticKind::HoverTick, out);
        } else {
            drag.anchor_px_y = current_px_y;
        }
    }
    state.wrist.scroll_drag = Some(drag);
    let ray_hit = RayHit {
        distance,
        uv: Vec2::new(u, v),
        world_point,
        world_normal,
    };
    let laser = math::compute_laser_visual(
        origin,
        dir,
        Vec3::from(input.hmd_pose.translation),
        Some(ray_hit),
    );
    (laser, true)
}
