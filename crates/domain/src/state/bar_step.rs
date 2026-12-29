use glam::Vec3;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::desktop_bar::hit_test_desktop_bar;
use crate::math::{self, RayHit};
use crate::types::{
    ControllerSample, DesktopBarAction, FrameInput, Hand, HapticKind, LaserVisual, WindowId,
};

use super::{AppState, InteractionMode, bar_radial};

fn infer_hand(state: &AppState, ctrl: &ControllerSample) -> Hand {
    let raw_origin = Vec3::from(ctrl.pose.translation);
    match (state.filtered_rays[0], state.filtered_rays[1]) {
        (Some((left, _)), Some((right, _))) => {
            if (raw_origin - left).length_squared() <= (raw_origin - right).length_squared() {
                Hand::Left
            } else {
                Hand::Right
            }
        }
        (Some(_), None) => Hand::Left,
        (None, Some(_)) => Hand::Right,
        (None, None) => Hand::Left,
    }
}

/// Raycasts a controller against all desktop control bars and returns the closest actionable hit.
#[must_use]
pub fn raycast_desktop_bar(
    state: &AppState,
    ctrl: &ControllerSample,
) -> Option<(WindowId, RayHit, DesktopBarAction)> {
    state.raycast_desktop_bars(infer_hand(state, ctrl), ctrl)
}

fn execute_bar_action(
    state: &mut AppState,
    window_id: WindowId,
    action: DesktopBarAction,
    out: &mut CommandBuffer,
) {
    match action {
        DesktopBarAction::ToggleLock => state.toggle_window_lock(window_id, out),
        DesktopBarAction::ToggleSettings => state.toggle_window_settings(window_id, out),
        DesktopBarAction::DeleteWindow => state.delete_window(window_id, out),
        DesktopBarAction::MonitorSwitch => {}
        DesktopBarAction::SetFps(fps) => state.set_window_fps(window_id, fps, out),
        DesktopBarAction::SetOpacityPercent(pct) => {
            state.set_window_opacity(window_id, pct, out);
        }
    }
}

/// Processes pointer hover/click on a window's desktop control bar while isolating OS input.
#[allow(clippy::too_many_arguments)]
pub(super) fn step_bar_hit(
    state: &mut AppState,
    window_id: WindowId,
    hand: Hand,
    ctrl: &ControllerSample,
    hit: RayHit,
    trigger_rising: bool,
    input: &FrameInput,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let Some(win) = state.window(window_id).copied() else {
        return LaserVisual::default();
    };
    let monitor_count = state.monitor_layout.monitors.len();
    let prev_hovered = win.bar.hovered;
    let mut hovered = hit_test_desktop_bar(
        hit.uv,
        win.locked,
        state.is_settings_open(window_id),
        monitor_count,
    );
    let mut pressed = match state.mode {
        InteractionMode::BarInteracting {
            hand: prev_hand,
            window_id: prev_wid,
            pressed,
            ..
        } if prev_hand == hand && prev_wid == window_id => pressed,
        _ => None,
    };
    let mut dragging_opacity = false;
    let mut confirmed = false;

    if pressed.is_none() && trigger_rising && hovered == Some(DesktopBarAction::MonitorSwitch) {
        return bar_radial::start_monitor_press(state, window_id, hand, ctrl, hit, input, out);
    }

    if pressed.is_none() && trigger_rising {
        if let Some(action) = hovered {
            if state.gather_active {
                state.commit_gather(window_id, out);
            }
            pressed = Some(action);
            if let DesktopBarAction::SetOpacityPercent(pct) = action {
                state.set_window_opacity(window_id, pct, out);
                dragging_opacity = true;
            }
        }
    } else if pressed.is_some() && !ctrl.trigger_value.is_finite() {
        pressed = None;
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(action) = pressed.take()
        && hovered == Some(action)
    {
        emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
        confirmed = true;
        execute_bar_action(state, window_id, action, out);
        let Some(updated) = state.window(window_id).copied() else {
            return LaserVisual::default();
        };
        let count = state.monitor_layout.monitors.len();
        hovered = hit_test_desktop_bar(
            hit.uv,
            updated.locked,
            state.is_settings_open(window_id),
            count,
        );
    }

    if !confirmed && prev_hovered != hovered && hovered.is_some() {
        emit_haptic(state, hand, HapticKind::HoverTick, out);
    }
    if let Some(w) = state.window_mut(window_id)
        && (w.bar.hovered != hovered || w.bar.pressed != pressed)
    {
        w.bar.hovered = hovered;
        w.bar.pressed = pressed;
        w.bar.dirty = true;
    }
    state.mode = InteractionMode::BarInteracting {
        hand,
        window_id,
        hovered,
        pressed,
        dragging_opacity,
    };
    let (origin, dir) = state.controller_ray_for(hand, ctrl);
    math::compute_laser_visual(
        origin,
        dir,
        Vec3::from(input.hmd_pose.translation),
        Some(hit),
    )
}

/// Clears residual hover/press state on every bar that is not the active interaction target.
pub fn clear_bar_interaction(state: &mut AppState) {
    let active_wid = match state.mode {
        InteractionMode::BarInteracting { window_id, .. }
        | InteractionMode::MonitorRadial { window_id, .. } => Some(window_id),
        _ => None,
    };
    for slot in &mut state.windows {
        let Some(win) = slot else { continue };
        if Some(win.id) != active_wid && (win.bar.hovered.is_some() || win.bar.pressed.is_some()) {
            win.bar.hovered = None;
            win.bar.pressed = None;
            win.bar.dirty = true;
        }
    }
}

/// Flushes pending `RedrawDesktopBar(window_id)` commands for all dirty visible windows.
pub fn flush_bar_redraw(state: &mut AppState, out: &mut CommandBuffer) {
    if !state.desktop_visible {
        return;
    }
    for slot in &mut state.windows {
        let Some(win) = slot else { continue };
        if win.bar.dirty {
            win.bar.dirty = false;
            out.push(AppCommand::RedrawDesktopBar(win.id));
        }
    }
}
