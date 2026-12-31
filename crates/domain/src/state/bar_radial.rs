use crate::commands::{AppCommand, CommandBuffer};
use crate::types::{
    ControllerSample, DesktopBarAction, FrameInput, Hand, LaserVisual, OverlayId, WindowId,
};

use super::radial_closed::step_closed;
use super::radial_geom::{RadialCtx, laser_with_hit};
use super::radial_open::step_open;
use super::{AppState, InteractionMode};

pub(super) fn start_monitor_press(
    state: &mut AppState,
    window_id: WindowId,
    hand: Hand,
    ctrl: &ControllerSample,
    hit: crate::math::RayHit,
    input: &FrameInput,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let Some(win) = state.window(window_id).copied() else {
        return LaserVisual::default();
    };
    if win.locked || state.monitor_layout.monitors.len() < 2 {
        return LaserVisual::default();
    }
    if state.gather_active {
        state.commit_gather(window_id, out);
    }
    if let Some(w) = state.window_mut(window_id) {
        w.bar.hovered = Some(DesktopBarAction::MonitorSwitch);
        w.bar.pressed = Some(DesktopBarAction::MonitorSwitch);
        w.bar.dirty = true;
    }
    state.mode = InteractionMode::MonitorRadial {
        hand,
        window_id,
        press_start_ms: input.now_ms,
        radial_open: false,
        selected: None,
        radial_pose: win.bar_pose,
    };
    let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
    laser_with_hit(origin, dir, input, Some(hit))
}

pub(super) fn step_monitor_radial(
    state: &mut AppState,
    input: &FrameInput,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let InteractionMode::MonitorRadial {
        hand,
        window_id,
        press_start_ms,
        radial_open,
        selected,
        radial_pose,
    } = state.mode
    else {
        return LaserVisual::default();
    };
    let ctrl = *state.controller(input, hand);
    let monitor_count = state.monitor_layout.monitors.len();
    let valid = state.desktop_visible
        && state.window(window_id).is_some_and(|w| !w.locked)
        && monitor_count >= 2
        && ctrl.valid
        && ctrl.actions_sampled
        && ctrl.trigger_value.is_finite();
    if !valid {
        cancel_if_active(state, window_id, out);
        return LaserVisual::default();
    }
    let released = ctrl.trigger_value <= state.config.input.trigger_release_threshold;
    let ctx = RadialCtx {
        hand,
        window_id,
        press_start_ms,
        selected,
        radial_pose,
    };
    if radial_open {
        step_open(state, input, out, &ctx, &ctrl, monitor_count, released)
    } else {
        step_closed(state, input, out, &ctx, &ctrl, monitor_count, released)
    }
}

pub(super) fn cancel_if_active(state: &mut AppState, window_id: WindowId, out: &mut CommandBuffer) {
    if let InteractionMode::MonitorRadial {
        window_id: wid,
        radial_open,
        ..
    } = state.mode
        && wid == window_id
    {
        let desktop_visible = state.desktop_visible;
        if let Some(win) = state.window_mut(wid) {
            let restore_pose = win.bar_pose;
            win.bar.hovered = None;
            win.bar.pressed = None;
            win.bar.dirty = true;
            if radial_open && desktop_visible {
                out.push(AppCommand::SetOverlayTransform {
                    target: OverlayId::DesktopBar(wid),
                    transform: restore_pose,
                });
            }
        }
        state.mode = if state.is_desktop_visible() {
            InteractionMode::Idle
        } else {
            InteractionMode::Hidden
        };
    }
}

pub(super) fn cancel_any_active(state: &mut AppState, out: &mut CommandBuffer) {
    if let InteractionMode::MonitorRadial { window_id, .. } = state.mode {
        cancel_if_active(state, window_id, out);
    }
}
