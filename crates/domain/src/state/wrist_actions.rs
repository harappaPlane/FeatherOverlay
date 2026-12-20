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
    out: &mut CommandBuffer,
) {
    emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
    match action {
        WristButtonAction::ToggleDesktop => {
            state.set_desktop_visible(!state.desktop_visible, out);
        }
        WristButtonAction::SwitchMonitor => state.cycle_monitor(out),
        WristButtonAction::ResetPose => state.reset_pose(hmd_pose, out),
        WristButtonAction::ToggleKeyboard => {
            if state.keyboard_visible {
                state.set_keyboard_visible(false, out);
            } else if state.desktop_visible {
                state.set_keyboard_visible(true, out);
            }
        }
        WristButtonAction::ToggleQuickSettings => {
            state.wrist.quick_settings_open = !state.wrist.quick_settings_open;
            state.wrist.dirty = true;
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
                    WristButtonAction::AdjustOpacity(_) => {
                        out.push(AppCommand::SetOverlayAlpha {
                            target: OverlayId::Desktop,
                            alpha: state.config.display.opacity,
                        });
                    }
                    WristButtonAction::ToggleKeyboardLayout => {
                        state.keyboard.release_all_silent(prev_layout, out);
                        out.push(AppCommand::SetKeyboardLayout(state.config.keyboard.layout));
                    }
                    _ => {}
                }
            }
        }
    }
}
