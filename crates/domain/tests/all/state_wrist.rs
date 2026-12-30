use crate::common;

use common::{
    aim_at_wrist_button, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppState, DeviceBattery, Hand, InteractionMode, MAX_TRACKED_DEVICES, OverlayId,
    WristButtonAction, new_command_buffer,
};

#[test]
fn wrist_priority_raycast_os_isolation_and_diff_redraws() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let right = aim_at_wrist_button(wrist_world, &cfg, WristButtonAction::ToggleSettings);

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

    // Open the floating settings panel from the wrist gear.
    let mut t = 60_040_u64;
    let open_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    assert!(state.settings.visible && state.is_settings_panel_visible());
    assert!(open_cmds.contains(&AppCommand::RedrawSettings));
    assert!(open_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: true,
    }));

    let close_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    assert!(!state.settings.visible);
    assert!(close_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
    assert!(matches!(
        state.mode,
        InteractionMode::WristInteracting {
            pressed_btn: None,
            hovered_btn: Some(WristButtonAction::ToggleSettings),
            ..
        }
    ));
}
