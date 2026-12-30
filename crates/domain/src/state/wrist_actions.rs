use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::types::{Hand, HapticKind, OverlayId, WristButtonAction};
use crate::wrist;

use super::AppState;

/// Executes the confirmed wrist launcher or quick-settings button action.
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
        WristButtonAction::ToggleQuickSettings => state.wrist.toggle_quick_settings(),
        WristButtonAction::ToggleBatteryDetail => {
            state.wrist.toggle_battery_detail();
        }
        WristButtonAction::CycleTheme => {
            state.wrist.dirty = true;
            out.push(AppCommand::CycleTheme);
        }
        _ => {
            let prev_layout = state.config.keyboard.layout;
            if wrist::apply_quick_setting(action, &mut state.config) {
                state.wrist.dirty = true;
                out.push(AppCommand::SaveConfigAsync);
                match action {
                    WristButtonAction::AdjustDiagonal(_) => {
                        state.recompute_all_window_sizes(out);
                        state.sync_keyboard_pose(out);
                    }
                    WristButtonAction::ToggleKeyboardLayout
                    | WristButtonAction::CycleKeyboardSize => {
                        state.keyboard.release_all_silent(prev_layout, out);
                        out.push(AppCommand::SetKeyboardLayout {
                            kind: state.config.keyboard.layout,
                            size: state.config.keyboard.size,
                        });
                        if state.keyboard_visible {
                            out.push(AppCommand::SetOverlayWidth {
                                target: OverlayId::Keyboard,
                                width_meters: state.effective_keyboard_width(),
                            });
                        }
                        state.sync_keyboard_pose(out);
                    }
                    WristButtonAction::ToggleLanguage => {
                        for win in state.windows.iter_mut().flatten() {
                            win.bar.dirty = true;
                        }
                        state.wrist.media_dirty = true;
                        state.wrist.battery_dirty = true;
                        state.wrist.toast_dirty = true;
                    }
                    _ => {}
                }
            }
        }
    }
}
