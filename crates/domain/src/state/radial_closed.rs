use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::desktop_bar::{DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS, radial_overlay_pose};
use crate::math;
use crate::types::{ControllerSample, FrameInput, HapticKind, LaserVisual, OverlayId};

use super::bar_radial::cancel_if_active;
use super::radial_geom::{
    RadialCtx, in_expanded_monitor_button, laser_with_hit, monitor_button_anchor,
};
use super::{AppState, InteractionMode};

pub(super) fn step_closed(
    state: &mut AppState,
    input: &FrameInput,
    out: &mut CommandBuffer,
    ctx: &RadialCtx,
    ctrl: &ControllerSample,
    monitor_count: usize,
    released: bool,
) -> LaserVisual {
    let hand = ctx.hand;
    let window_id = ctx.window_id;
    let Some(win) = state.window(window_id).copied() else {
        cancel_if_active(state, window_id, out);
        return LaserVisual::default();
    };
    let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
    let bar_h = DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_ASPECT_RATIO;
    if released {
        let within =
            math::ray_intersect_overlay(origin, dir, win.bar_pose, DESKTOP_BAR_WIDTH_METERS, bar_h)
                .is_some_and(|hit| in_expanded_monitor_button(hit.uv));
        if let Some(w) = state.window_mut(window_id) {
            w.bar.pressed = None;
            w.bar.dirty = true;
        }
        state.mode = InteractionMode::Idle;
        if within {
            let next = (win.monitor_idx + 1) % monitor_count;
            emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
            state.set_window_monitor(window_id, next, out);
        }
        return LaserVisual::default();
    }
    if input.now_ms.saturating_sub(ctx.press_start_ms) < state.config.input.radial_hold_ms {
        let hit =
            math::ray_intersect_overlay(origin, dir, win.bar_pose, DESKTOP_BAR_WIDTH_METERS, bar_h);
        return laser_with_hit(origin, dir, input, hit);
    }
    state.close_popover();
    let anchor = monitor_button_anchor(origin, dir, win.bar_pose);
    let radial_pose = radial_overlay_pose(win.bar_pose, anchor);
    out.push(AppCommand::SetOverlayTransform {
        target: OverlayId::DesktopBar(window_id),
        transform: radial_pose,
    });
    emit_haptic(state, hand, HapticKind::HoverTick, out);
    if let Some(w) = state.window_mut(window_id) {
        w.bar.dirty = true;
    }
    state.mode = InteractionMode::MonitorRadial {
        hand,
        window_id,
        press_start_ms: ctx.press_start_ms,
        radial_open: true,
        selected: None,
        radial_pose,
    };
    let hit =
        math::ray_intersect_plane(origin, dir, radial_pose).map(super::radial_geom::hit_from_plane);
    laser_with_hit(origin, dir, input, hit)
}
