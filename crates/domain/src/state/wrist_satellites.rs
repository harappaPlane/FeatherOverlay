use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::types::{Hand, OverlayId};
use crate::wrist::{SatelliteAnim, satellite_relative_transform, satellite_width_meters};

use super::AppState;
use super::wrist_step::hand_role;

pub(super) const fn satellite_target(idx: usize) -> OverlayId {
    match idx {
        0 => OverlayId::WristMedia,
        1 => OverlayId::WristBattery,
        _ => OverlayId::WristToast,
    }
}

pub(super) fn anim_ref(state: &AppState, idx: usize) -> &SatelliteAnim {
    match idx {
        0 => &state.wrist.media_anim,
        1 => &state.wrist.battery_anim,
        _ => &state.wrist.toast_anim,
    }
}

fn anim_mut(state: &mut AppState, idx: usize) -> &mut SatelliteAnim {
    match idx {
        0 => &mut state.wrist.media_anim,
        1 => &mut state.wrist.battery_anim,
        _ => &mut state.wrist.toast_anim,
    }
}

pub(super) fn sat_interactive(state: &AppState, idx: usize) -> bool {
    anim_ref(state, idx).is_interactive()
}

pub(super) fn sat_eased(state: &AppState, idx: usize) -> f32 {
    anim_ref(state, idx).eased()
}

fn target_open(state: &AppState, idx: usize) -> bool {
    match idx {
        0 => state.wrist.media_open,
        1 => state.wrist.battery_open,
        _ => !state.wrist.toast_list.is_empty(),
    }
}

fn clear_hover_for_target(state: &mut AppState, target: OverlayId) {
    if state.wrist.scroll_drag.is_some_and(|d| d.target == target) {
        state.wrist.scroll_drag = None;
    }
    match target {
        OverlayId::WristMedia => {
            if state.wrist.media_hovered.take().is_some()
                | state.wrist.media_pressed.take().is_some()
            {
                state.wrist.media_dirty = true;
            }
        }
        OverlayId::WristBattery => {}
        OverlayId::WristToast => {
            if state.wrist.toast_hovered.take().is_some()
                | state.wrist.toast_pressed.take().is_some()
            {
                state.wrist.toast_dirty = true;
            }
        }
        _ => {
            if state.wrist.hovered_btn.take().is_some() | state.wrist.pressed_btn.take().is_some() {
                state.wrist.dirty = true;
            }
        }
    }
}

fn step_one(
    state: &mut AppState,
    idx: usize,
    wrist_hand: Hand,
    wrist_rel: Affine3A,
    wrist_width: f32,
    dt_secs: f32,
    out: &mut CommandBuffer,
) {
    let target = satellite_target(idx);
    let open = target_open(state, idx);
    let step;
    let overlay_visible;
    let eased;
    {
        let anim = anim_mut(state, idx);
        anim.target_open = open;
        step = anim.step(dt_secs);
        overlay_visible = anim.overlay_visible;
        eased = anim.eased();
    }
    if step.show_overlay {
        state.wrist.satellite_pending_show[idx] = true;
    }
    if let Some(alpha) = step.emit_alpha {
        out.push(AppCommand::SetOverlayAlpha { target, alpha });
    }
    if step.hide_overlay {
        state.wrist.satellite_pending_show[idx] = false;
        out.push(AppCommand::SetOverlayVisible {
            target,
            visible: false,
        });
        state.wrist.last_satellite_rel[idx] = None;
        state.wrist.last_satellite_width[idx] = None;
        clear_hover_for_target(state, target);
    }
    if !overlay_visible {
        return;
    }
    let width = satellite_width_meters(target, wrist_width);
    let width_changed =
        state.wrist.last_satellite_width[idx].is_none_or(|prev| (prev - width).abs() > 1e-5);
    if width_changed {
        state.wrist.last_satellite_width[idx] = Some(width);
        out.push(AppCommand::SetOverlayWidth {
            target,
            width_meters: width,
        });
    }
    let rel = satellite_relative_transform(wrist_rel, target, wrist_width, eased);
    if rel.is_finite() && state.wrist.last_satellite_rel[idx] != Some(rel) {
        state.wrist.last_satellite_rel[idx] = Some(rel);
        out.push(AppCommand::SetOverlayTransformTrackedDevice {
            target,
            role: hand_role(wrist_hand),
            transform: rel,
        });
    }
}

pub(super) fn step_wrist_satellites(
    state: &mut AppState,
    wrist_hand: Hand,
    wrist_rel: Affine3A,
    wrist_width: f32,
    dt_secs: f32,
    out: &mut CommandBuffer,
) {
    for idx in 0..3 {
        step_one(state, idx, wrist_hand, wrist_rel, wrist_width, dt_secs, out);
    }
}

/// Resets all satellites when the wrist becomes hidden, emitting immediate hides.
pub(super) fn reset_on_wrist_hidden(state: &mut AppState, out: &mut CommandBuffer) {
    for idx in 0..3 {
        let target = satellite_target(idx);
        let was_visible = anim_ref(state, idx).overlay_visible;
        anim_mut(state, idx).reset_hidden();
        state.wrist.last_satellite_rel[idx] = None;
        state.wrist.last_satellite_width[idx] = None;
        state.wrist.satellite_pending_show[idx] = false;
        if was_visible {
            out.push(AppCommand::SetOverlayVisible {
                target,
                visible: false,
            });
        }
    }
    clear_hover_for_target(state, OverlayId::WristMedia);
    clear_hover_for_target(state, OverlayId::WristToast);
    if state.wrist.hovered_btn.take().is_some() | state.wrist.pressed_btn.take().is_some() {
        state.wrist.dirty = true;
    }
    state.wrist.hovered_surface = None;
    state.wrist.scroll_drag = None;
    state.wrist.battery_scroll_accum = 0.0;
    state.wrist.toast_scroll_accum = 0.0;
}
