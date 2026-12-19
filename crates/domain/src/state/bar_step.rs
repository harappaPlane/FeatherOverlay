use glam::{Affine3A, Vec3};

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::desktop_bar::{
    DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS, hit_test_desktop_bar,
};
use crate::math::{self, RayHit};
use crate::types::{ControllerSample, DesktopBarAction, Hand, HapticKind, LaserVisual};

use super::{AppState, InteractionMode};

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

/// Raycasts a controller against the desktop control bar and returns an actionable hit.
#[must_use]
pub fn raycast_desktop_bar(
    state: &AppState,
    ctrl: &ControllerSample,
) -> Option<(RayHit, DesktopBarAction)> {
    raycast_desktop_bar_for_hand(state, infer_hand(state, ctrl), ctrl)
}

pub(super) fn raycast_desktop_bar_for_hand(
    state: &AppState,
    hand: Hand,
    ctrl: &ControllerSample,
) -> Option<(RayHit, DesktopBarAction)> {
    if !state.desktop_visible || !ctrl.valid {
        return None;
    }
    let (origin, dir) = state.controller_ray_for(hand, ctrl);
    let width = DESKTOP_BAR_WIDTH_METERS;
    let height = width / DESKTOP_BAR_ASPECT_RATIO;
    let hit = math::ray_intersect_overlay(origin, dir, state.desktop_bar_pose, width, height)?;
    let action = hit_test_desktop_bar(
        hit.uv,
        state.desktop_bar.locked,
        state.desktop_bar.picker_open,
        state.monitor_layout.monitors.len(),
    )?;
    Some((hit, action))
}

fn execute_bar_action(state: &mut AppState, action: DesktopBarAction, out: &mut CommandBuffer) {
    match action {
        DesktopBarAction::ToggleLock => {
            state.desktop_bar.locked = !state.desktop_bar.locked;
            if state.desktop_bar.locked {
                state.desktop_bar.picker_open = false;
                state.cancel_active_interaction(out);
                state
                    .keyboard
                    .release_all(state.config.keyboard.layout, out);
                state.pointer.reset_hover();
                out.push(AppCommand::ReleaseAllInputs);
            }
            state.desktop_bar.dirty = true;
        }
        DesktopBarAction::ToggleMonitorPicker => {
            if !state.desktop_bar.locked {
                state.desktop_bar.picker_open = !state.desktop_bar.picker_open;
                if state.desktop_bar.picker_open && state.keyboard_visible {
                    state.set_keyboard_visible(false, out);
                }
                state.desktop_bar.dirty = true;
            }
        }
        DesktopBarAction::SelectMonitor(index) => {
            if !state.desktop_bar.locked {
                state.desktop_bar.picker_open = false;
                state.switch_to_monitor(index, out);
                state.desktop_bar.dirty = true;
            }
        }
    }
}

/// Processes pointer hover/click on the desktop control bar while isolating OS input.
pub(super) fn step_bar_hit(
    state: &mut AppState,
    hand: Hand,
    ctrl: &ControllerSample,
    hit: RayHit,
    trigger_rising: bool,
    hmd_pose: Affine3A,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let monitor_count = state.monitor_layout.monitors.len();
    let prev_hovered = state.desktop_bar.hovered;
    let mut hovered = hit_test_desktop_bar(
        hit.uv,
        state.desktop_bar.locked,
        state.desktop_bar.picker_open,
        monitor_count,
    );
    let mut pressed = match state.mode {
        InteractionMode::BarInteracting {
            hand: prev_hand,
            pressed,
            ..
        } if prev_hand == hand => pressed,
        _ => None,
    };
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
        emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
        confirmed = true;
        execute_bar_action(state, action, out);
        let count = state.monitor_layout.monitors.len();
        hovered = hit_test_desktop_bar(
            hit.uv,
            state.desktop_bar.locked,
            state.desktop_bar.picker_open,
            count,
        );
    }

    if !confirmed && prev_hovered != hovered && hovered.is_some() {
        emit_haptic(state, hand, HapticKind::HoverTick, out);
    }
    if state.desktop_bar.hovered != hovered || state.desktop_bar.pressed != pressed {
        state.desktop_bar.hovered = hovered;
        state.desktop_bar.pressed = pressed;
        state.desktop_bar.dirty = true;
    }
    state.mode = InteractionMode::BarInteracting {
        hand,
        hovered,
        pressed,
    };
    let (origin, dir) = state.controller_ray_for(hand, ctrl);
    math::compute_laser_visual(origin, dir, Vec3::from(hmd_pose.translation), Some(hit))
}

/// Clears residual hover/press state when the bar is not the active interaction target.
pub fn clear_bar_interaction(state: &mut AppState) {
    if matches!(state.mode, InteractionMode::BarInteracting { .. }) {
        return;
    }
    if state.desktop_bar.hovered.is_some() || state.desktop_bar.pressed.is_some() {
        state.desktop_bar.hovered = None;
        state.desktop_bar.pressed = None;
        state.desktop_bar.dirty = true;
    }
}

/// Flushes a pending `RedrawDesktopBar` command when the bar is dirty and visible.
pub fn flush_bar_redraw(state: &mut AppState, out: &mut CommandBuffer) {
    if state.desktop_visible && state.desktop_bar.dirty {
        state.desktop_bar.dirty = false;
        out.push(AppCommand::RedrawDesktopBar);
    }
}
