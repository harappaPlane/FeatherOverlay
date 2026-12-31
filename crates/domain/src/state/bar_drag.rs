use glam::Vec3;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::desktop_bar::opacity_percent_from_uv;
use crate::math;
use crate::types::{DesktopBarAction, FrameInput, HapticKind, LaserVisual, OverlayId};

use super::{AppState, InteractionMode};

/// Continues an active opacity slider drag until trigger release, saving config on drop.
pub(super) fn step_active_opacity_drag(
    state: &mut AppState,
    input: &FrameInput,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let InteractionMode::BarInteracting {
        hand, window_id, ..
    } = state.mode
    else {
        return LaserVisual::default();
    };
    let ctrl = *state.controller(input, hand);
    let valid_window = state.desktop_visible
        && state.is_settings_open(window_id)
        && state.window(window_id).is_some_and(|w| !w.locked);
    if !valid_window {
        if let Some(win) = state.window_mut(window_id) {
            win.bar.hovered = None;
            win.bar.pressed = None;
            win.bar.dirty = true;
        }
        state.mode = if state.is_desktop_visible() {
            InteractionMode::Idle
        } else {
            InteractionMode::Hidden
        };
        return LaserVisual::default();
    }

    let released = !ctrl.valid
        || !ctrl.actions_sampled
        || !ctrl.trigger_value.is_finite()
        || ctrl.trigger_value <= state.config.input.trigger_release_threshold;
    if released {
        if ctrl.valid
            && ctrl.trigger_value.is_finite()
            && let Some(win) = state.window(window_id)
        {
            state.config.display.opacity = win.opacity;
            out.push(AppCommand::SaveConfigAsync);
            emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
        }
        if let Some(win) = state.window_mut(window_id) {
            win.bar.pressed = None;
            win.bar.dirty = true;
        }
        state.mode = InteractionMode::Idle;
        return LaserVisual::default();
    }

    let hit = state.raycast_overlay(hand, &ctrl, OverlayId::DesktopBar(window_id));
    let mut active_action = state.window(window_id).and_then(|w| w.bar.pressed);
    if let Some(h) = hit {
        let pct = opacity_percent_from_uv(h.uv);
        state.set_window_opacity(window_id, pct, out);
        let act = Some(DesktopBarAction::SetOpacityPercent(pct));
        if let Some(win) = state.window_mut(window_id)
            && (win.bar.hovered != act || win.bar.pressed != act)
        {
            win.bar.hovered = act;
            win.bar.pressed = act;
            win.bar.dirty = true;
        }
        active_action = act;
    }
    state.mode = InteractionMode::BarInteracting {
        hand,
        window_id,
        hovered: active_action,
        pressed: active_action,
        dragging_opacity: true,
    };
    let (origin, dir) = state.hands.controller_ray_for(hand, &ctrl);
    math::compute_laser_visual(origin, dir, Vec3::from(input.hmd_pose.translation), hit)
}
