use crate::common;

use common::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, OverlayId, WristButtonAction,
    new_command_buffer,
};

fn setup() -> (AppConfig, AppState, CommandBuffer, ControllerSample) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    (cfg, state, cmds, left)
}

#[test]
fn wrist_settings_gear_toggles_settings_panel_with_redraw_and_visibility() {
    let (cfg, mut state, mut cmds, left) = setup();
    let mut t = 100_u64;

    let mut open_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    t += 11;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    open_cmds.extend_from_slice(&cmds);
    assert!(state.settings.visible && state.is_settings_panel_visible());
    assert!(open_cmds.contains(&AppCommand::RedrawSettings));
    assert!(open_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: true,
    }));

    let mut close_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    t += 11;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    close_cmds.extend_from_slice(&cmds);
    assert!(!state.settings.visible && !state.is_settings_panel_visible());
    assert!(close_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
    assert!(!close_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: true,
    }));
}
