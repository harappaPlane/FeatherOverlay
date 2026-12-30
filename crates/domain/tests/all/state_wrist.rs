use crate::common;

use common::{
    aim_at_wrist_button, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppState, DeviceBattery, Hand, InteractionMode, KeyboardLayoutKind, KeyboardSize,
    MAX_TRACKED_DEVICES, OverlayId, WristButtonAction, WristView, new_command_buffer,
};

#[test]
fn wrist_priority_raycast_os_isolation_and_diff_redraws() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let right = aim_at_wrist_button(
        wrist_world,
        &cfg,
        WristButtonAction::ToggleQuickSettings,
        WristView::Home,
    );

    // Wrist raycast beats Desktop behind it and isolates OS mouse commands.
    state.tick(&wrist_frame(100, left, right), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert!(matches!(
        state.mode,
        InteractionMode::WristInteracting {
            hand: Hand::Right,
            ..
        }
    ));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::MoveMouseAbs { .. } | AppCommand::MouseButton { .. }
    )));
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    // Stationary tick and 1-second boundary within the same minute: no redraw.
    state.tick(&wrist_frame(200, left, right), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    state.tick(&wrist_frame(1_000, left, right), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // 60-second minute rollover MUST redraw.
    state.tick(&wrist_frame(60_000, left, right), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    // Battery change -> RedrawWristUi.
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    batteries[0] = DeviceBattery {
        present: true,
        level: 0.75,
        is_charging: false,
    };
    let mut battery_frame = wrist_frame(60_020, left, right);
    battery_frame.batteries = batteries;
    state.tick(&battery_frame, &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    // Open the 7-row QuickSettings view.
    let mut t = 60_040_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::QuickSettings);

    let theme_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::CycleTheme,
        &mut t,
        &mut cmds,
    );
    assert!(theme_cmds.contains(&AppCommand::CycleTheme));

    let reduce_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleReduceTransparency,
        &mut t,
        &mut cmds,
    );
    assert!(state.effective_config().ui.reduce_transparency);
    assert!(reduce_cmds.contains(&AppCommand::SaveConfigAsync));

    let before_diag = state.effective_config().display.diagonal_meters;
    let diag_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::AdjustDiagonal(1),
        &mut t,
        &mut cmds,
    );
    assert!((state.effective_config().display.diagonal_meters - (before_diag + 0.1)).abs() < 1e-4);
    assert!(diag_cmds.iter().any(|x| matches!(
        x,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(0),
            ..
        }
    )));
    assert!(diag_cmds.contains(&AppCommand::SaveConfigAsync));

    let layout_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboardLayout,
        &mut t,
        &mut cmds,
    );
    assert_eq!(
        state.effective_config().keyboard.layout,
        KeyboardLayoutKind::Us
    );
    assert!(layout_cmds.contains(&AppCommand::SetKeyboardLayout {
        kind: KeyboardLayoutKind::Us,
        size: state.effective_config().keyboard.size,
    }));
    assert!(layout_cmds.contains(&AppCommand::SaveConfigAsync));

    let before_size = state.effective_config().keyboard.size;
    let size_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::CycleKeyboardSize,
        &mut t,
        &mut cmds,
    );
    assert_ne!(state.effective_config().keyboard.size, before_size);
    assert!(matches!(
        state.effective_config().keyboard.size,
        KeyboardSize::Minimum | KeyboardSize::Compact | KeyboardSize::FullSize
    ));
    assert!(size_cmds.contains(&AppCommand::SaveConfigAsync));
    assert!(size_cmds.contains(&AppCommand::SetKeyboardLayout {
        kind: KeyboardLayoutKind::Us,
        size: state.effective_config().keyboard.size,
    }));

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleWristHand,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.effective_config().wrist.hand, Hand::Right);
    assert!(!matches!(
        state.mode,
        InteractionMode::WristInteracting { .. }
    ));
}
