use glam::Vec2;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::types::{
    ControllerSample, Hand, HapticKind, MediaControlCmd, OverlayId, WristMediaHit, WristToastHit,
};
use crate::wrist;

use super::{AppState, InteractionMode, wrist_scroll};

fn clear_wrist_button_state(state: &mut AppState) {
    let had_hover = state.wrist.hovered_btn.take().is_some();
    let had_press = state.wrist.pressed_btn.take().is_some();
    if had_hover || had_press {
        state.wrist.dirty = true;
    }
}

fn clear_media_state(state: &mut AppState) {
    let had_hover = state.wrist.media_hovered.take().is_some();
    let had_press = state.wrist.media_pressed.take().is_some();
    if had_hover || had_press {
        state.wrist.media_dirty = true;
    }
}

fn clear_toast_state(state: &mut AppState) {
    let had_hover = state.wrist.toast_hovered.take().is_some();
    let had_press = state.wrist.toast_pressed.take().is_some();
    if had_hover || had_press {
        state.wrist.toast_dirty = true;
    }
}

pub(super) fn clear_all_wrist_hover(state: &mut AppState) {
    clear_wrist_button_state(state);
    clear_media_state(state);
    clear_toast_state(state);
    state.wrist.hovered_surface = None;
    state.wrist.battery_scroll_accum = 0.0;
    state.wrist.toast_scroll_accum = 0.0;
}

pub(super) fn prepare_wrist_surface(state: &mut AppState) {
    clear_media_state(state);
    clear_toast_state(state);
    state.wrist.hovered_surface = Some(OverlayId::Wrist);
}

fn media_hit_matches(pressed: WristMediaHit, hovered: WristMediaHit) -> bool {
    match (pressed, hovered) {
        (WristMediaHit::SeekBar(_), WristMediaHit::SeekBar(_)) => true,
        _ => pressed == hovered,
    }
}

fn media_seek_ratio_from_uv(uv: Vec2) -> f32 {
    if !uv.x.is_finite() {
        return 0.0;
    }
    ((uv.x * wrist::WRIST_MEDIA_TEX_WIDTH as f32 - 22.0) / 468.0).clamp(0.0, 1.0)
}

fn hit_option_kind_changed(prev: Option<WristMediaHit>, next: Option<WristMediaHit>) -> bool {
    match (prev, next) {
        (Some(p), Some(n)) => !media_hit_matches(p, n),
        (None, None) => false,
        _ => true,
    }
}

pub(super) fn step_media_interaction(
    state: &mut AppState,
    opp_hand: Hand,
    uv: Vec2,
    ctrl: &ControllerSample,
    trigger_rising: bool,
    out: &mut CommandBuffer,
) {
    clear_wrist_button_state(state);
    clear_toast_state(state);
    state.wrist.hovered_surface = Some(OverlayId::WristMedia);

    let can_seek = state.wrist.last_media.can_seek;
    let prev_hovered = state.wrist.media_hovered;
    let prev_pressed = state.wrist.media_pressed;
    let hovered = wrist::hit_test_wrist_media(uv, can_seek);
    let mut pressed = prev_pressed;
    let mut confirmed = false;

    if pressed.is_none() && trigger_rising {
        pressed = hovered;
    } else if pressed.is_some() && !ctrl.trigger_value.is_finite() {
        pressed = None;
    } else if let Some(WristMediaHit::SeekBar(prev_r)) = pressed {
        if ctrl.trigger_value <= state.config.input.trigger_release_threshold {
            let r = if can_seek {
                media_seek_ratio_from_uv(uv)
            } else {
                prev_r
            };
            pressed = None;
            if can_seek {
                out.push(AppCommand::MediaControl(MediaControlCmd::SeekRatio(r)));
                emit_haptic(state, opp_hand, HapticKind::ButtonConfirm, out);
                if state.wrist.last_media.duration_secs > 0 {
                    let dur = state.wrist.last_media.duration_secs;
                    state.wrist.last_media.position_secs =
                        (r * dur as f32).round().clamp(0.0, dur as f32) as u32;
                }
                state.wrist.media_seek_only_dirty = true;
                confirmed = true;
            }
        } else {
            let live_r = media_seek_ratio_from_uv(uv);
            pressed = Some(WristMediaHit::SeekBar(live_r));
            if (live_r - prev_r).abs() > 1e-3 {
                state.wrist.media_seek_only_dirty = true;
            }
        }
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(p) = pressed.take()
        && let Some(h) = hovered
        && media_hit_matches(p, h)
    {
        let cmd = match h {
            WristMediaHit::Prev => MediaControlCmd::Prev,
            WristMediaHit::PlayPause => MediaControlCmd::PlayPause,
            WristMediaHit::Next => MediaControlCmd::Next,
            WristMediaHit::SeekBar(r) => MediaControlCmd::SeekRatio(r.clamp(0.0, 1.0)),
        };
        out.push(AppCommand::MediaControl(cmd));
        emit_haptic(state, opp_hand, HapticKind::ButtonConfirm, out);
        confirmed = true;
    }

    let hover_kind_changed = hit_option_kind_changed(prev_hovered, hovered);
    if !confirmed && hover_kind_changed && hovered.is_some() {
        emit_haptic(state, opp_hand, HapticKind::HoverTick, out);
    }
    let pressed_kind_changed = hit_option_kind_changed(prev_pressed, pressed);
    if hover_kind_changed || pressed_kind_changed {
        state.wrist.media_dirty = true;
    }
    state.wrist.media_hovered = hovered;
    state.wrist.media_pressed = pressed;
    state.mode = InteractionMode::WristInteracting {
        hand: opp_hand,
        hovered_btn: None,
        pressed_btn: None,
    };
}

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
        pressed = hovered;
    } else if pressed.is_some() && !ctrl.trigger_value.is_finite() {
        pressed = None;
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(p) = pressed.take()
        && hovered == Some(p)
    {
        let acted = match p {
            WristToastHit::ClearAll => state.wrist.toast_list.clear_all(),
            WristToastHit::DismissSlot(slot) => state.wrist.toast_list.dismiss_visible_slot(slot),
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

pub(super) fn step_battery_interaction(
    state: &mut AppState,
    opp_hand: Hand,
    ctrl: &ControllerSample,
    dt_secs: f32,
) {
    clear_wrist_button_state(state);
    clear_media_state(state);
    clear_toast_state(state);
    state.wrist.hovered_surface = Some(OverlayId::WristBattery);
    wrist_scroll::apply_battery_scroll(state, ctrl.stick.y, dt_secs);
    state.mode = InteractionMode::WristInteracting {
        hand: opp_hand,
        hovered_btn: None,
        pressed_btn: None,
    };
}
