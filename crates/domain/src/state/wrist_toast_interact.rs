use glam::Vec2;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::types::{
    ControllerSample, Hand, HapticKind, MAX_WRIST_TOASTS, OverlayId, ToastKind, WristToastHit,
};
use crate::wrist;

use super::wrist_satellite_interact::{clear_media_state, clear_wrist_button_state};
use super::{AppState, InteractionMode, wrist_drag_scroll, wrist_scroll};

pub(super) fn step_toast_interaction(
    state: &mut AppState,
    opp_hand: Hand,
    uv: Vec2,
    ctrl: &ControllerSample,
    trigger_rising: bool,
    dt_secs: f32,
    out: &mut CommandBuffer,
) {
    clear_wrist_button_state(state);
    clear_media_state(state);
    state.wrist.hovered_surface = Some(OverlayId::WristToast);

    let prev_hovered = state.wrist.toast_hovered;
    let mut hovered = wrist::hit_test_wrist_toast(uv, state.wrist.toast_list.visible_count());
    let mut pressed = state.wrist.toast_pressed;
    let mut confirmed = false;

    if pressed.is_none() && trigger_rising {
        if matches!(hovered, Some(WristToastHit::Card(_))) {
            wrist_drag_scroll::start_scroll_drag(state, opp_hand, OverlayId::WristToast, uv.y);
            state.wrist.toast_hovered = None;
            state.wrist.toast_pressed = None;
            state.mode = InteractionMode::WristInteracting {
                hand: opp_hand,
                hovered_btn: None,
                pressed_btn: None,
            };
            return;
        }
        pressed = hovered;
    } else if pressed.is_some() && !ctrl.trigger_value.is_finite() {
        pressed = None;
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(p) = pressed.take()
        && hovered == Some(p)
    {
        let acted = match p {
            WristToastHit::ClearAll => {
                let mut ids = [0u32; MAX_WRIST_TOASTS];
                let had_any = !state.wrist.toast_list.is_empty();
                let count = state.wrist.toast_list.clear_all_os_ids(&mut ids);
                for &os_id in &ids[..count] {
                    out.push(AppCommand::DismissOsNotification { os_id });
                }
                had_any
            }
            WristToastHit::DismissSlot(slot) => {
                if let Some(entry) = state.wrist.toast_list.dismiss_visible_slot_entry(slot) {
                    if let ToastKind::Windows { os_id } = entry.toast.kind {
                        out.push(AppCommand::DismissOsNotification { os_id });
                    }
                    true
                } else {
                    false
                }
            }
            WristToastHit::Card(_) => false,
        };
        if acted {
            state.wrist.toast_dirty = true;
            emit_haptic(state, opp_hand, HapticKind::ButtonConfirm, out);
            confirmed = true;
            hovered = wrist::hit_test_wrist_toast(uv, state.wrist.toast_list.visible_count());
        }
    }

    if wrist_scroll::apply_toast_scroll(state, ctrl.stick.y, dt_secs) {
        hovered = wrist::hit_test_wrist_toast(uv, state.wrist.toast_list.visible_count());
    }

    if !confirmed && prev_hovered != hovered && hovered.is_some() {
        emit_haptic(state, opp_hand, HapticKind::HoverTick, out);
    }
    if state.wrist.toast_hovered != hovered || state.wrist.toast_pressed != pressed {
        state.wrist.toast_hovered = hovered;
        state.wrist.toast_pressed = pressed;
        state.wrist.toast_dirty = true;
    }
    state.mode = InteractionMode::WristInteracting {
        hand: opp_hand,
        hovered_btn: None,
        pressed_btn: None,
    };
}
