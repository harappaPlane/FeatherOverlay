use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::types::Hand;
use crate::wrist::satellite_relative_transform;

use super::AppState;
use super::wrist_satellites::{anim_ref, satellite_target};
use super::wrist_step::hand_role;

/// Flushes satellite redraw commands and deferred `SetOverlayVisible(true)` commands.
pub(super) fn flush_satellite_redraws(state: &mut AppState, out: &mut CommandBuffer) {
    if state.wrist.media_anim.overlay_visible
        && (state.wrist.media_dirty || state.wrist.media_seek_only_dirty)
    {
        state.wrist.media_dirty = false;
        state.wrist.media_seek_only_dirty = false;
        out.push(AppCommand::RedrawWristMedia);
    }
    if state.wrist.battery_anim.overlay_visible && state.wrist.battery_dirty {
        state.wrist.battery_dirty = false;
        out.push(AppCommand::RedrawWristBattery);
    }
    if state.wrist.toast_anim.overlay_visible && state.wrist.toast_dirty {
        state.wrist.toast_dirty = false;
        out.push(AppCommand::RedrawWristToast);
    }
    for idx in 0..3 {
        if state.wrist.satellite_pending_show[idx] && anim_ref(state, idx).overlay_visible {
            state.wrist.satellite_pending_show[idx] = false;
            out.push(AppCommand::SetOverlayVisible {
                target: satellite_target(idx),
                visible: true,
            });
        }
    }
}

/// Re-emits transforms for currently visible satellites after a wrist grab move.
pub(super) fn emit_visible_satellite_transforms(
    state: &mut AppState,
    wrist_hand: Hand,
    wrist_rel: Affine3A,
    out: &mut CommandBuffer,
) {
    let wrist_width = state.config.wrist.width_meters;
    for idx in 0..3 {
        let (visible, eased) = {
            let anim = anim_ref(state, idx);
            (anim.overlay_visible, anim.eased())
        };
        if !visible {
            continue;
        }
        let target = satellite_target(idx);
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
}
