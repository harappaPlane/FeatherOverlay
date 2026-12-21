use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::types::{Hand, HapticKind, OverlayId, WristButtonAction, WristView};
use crate::wrist;

use super::AppState;

/// Executes the confirmed wrist launcher or quick-settings button action.
pub(super) fn execute_wrist_action(
    state: &mut AppState,
    hand: Hand,
    action: WristButtonAction,
    hmd_pose: Affine3A,
    now_ms: u64,
    out: &mut CommandBuffer,
) {
    emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
    match action {
        WristButtonAction::AddWindow => {
            if !state.desktop_visible {
                state.set_desktop_visible(true, out);
            }
        }
        WristButtonAction::ToggleDesktop => {
            state.set_desktop_visible(!state.desktop_visible, out);
        }
        WristButtonAction::ResetPose => state.reset_pose(hmd_pose, out),
        WristButtonAction::ToggleKeyboard => {
            if state.keyboard_visible {
                state.set_keyboard_visible(false, out);
            } else if state.desktop_visible {
                state.set_keyboard_visible(true, out);
            }
        }
        WristButtonAction::ToggleQuickSettings => state.wrist.toggle_quick_settings(),
        WristButtonAction::ToggleBatteryDetail => {
            if state.wrist.view == WristView::BatteryDetail {
                state.wrist.close_battery_detail();
            } else {
                state.wrist.open_battery_detail(now_ms);
            }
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
                        state.recompute_desktop_size();
                        state.desktop_width_dirty = false;
                        out.push(AppCommand::SetOverlayWidth {
                            target: OverlayId::Desktop,
                            width_meters: state.desktop_size.0,
                        });
                        state.sync_keyboard_pose(out);
                        state.sync_desktop_bar_pose(out);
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
                    _ => {}
                }
            }
        }
    }
}
