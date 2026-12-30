use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::types::{Hand, HapticKind, WristButtonAction};

use super::AppState;

/// Executes the confirmed wrist launcher button action.
pub(super) fn execute_wrist_action(
    state: &mut AppState,
    hand: Hand,
    action: WristButtonAction,
    hmd_pose: Affine3A,
    _now_ms: u64,
    out: &mut CommandBuffer,
) {
    if action == WristButtonAction::AddWindow && !state.can_add_window() {
        return;
    }
    emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
    match action {
        WristButtonAction::AddWindow => {
            state.add_window(hmd_pose, out);
        }
        WristButtonAction::ToggleDesktop => {
            state.toggle_desktop(hmd_pose, out);
        }
        WristButtonAction::ResetPose => state.reset_pose(hmd_pose, out),
        WristButtonAction::ToggleKeyboard => {
            if state.keyboard_visible {
                state.set_keyboard_visible(false, out);
            } else if state.is_desktop_visible() {
                state.set_keyboard_visible(true, out);
            }
        }
        WristButtonAction::ToggleMediaPlayer => {
            state.wrist.toggle_media_player();
            state.config.wrist.media_player_visible = state.wrist.media_open;
            state.wrist.dirty = true;
            state.wrist.media_dirty = true;
            out.push(AppCommand::SaveConfigAsync);
        }
        WristButtonAction::ToggleSettings => state.toggle_settings(hmd_pose, out),
        WristButtonAction::ToggleBatteryDetail => {
            state.wrist.toggle_battery_detail();
        }
    }
}
