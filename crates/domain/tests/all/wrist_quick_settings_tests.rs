use crate::common;

use common::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, WristButtonAction, WristView,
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
fn quick_settings_actions_emit_commands_and_update_config_with_save() {
    let (cfg, mut state, mut cmds, left) = setup();
    let mut t = 100_u64;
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

    assert!(!state.effective_config().ui.reduce_transparency);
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
    assert!(size_cmds.contains(&AppCommand::SaveConfigAsync));
    assert!(size_cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetKeyboardLayout { size, .. } if *size == state.effective_config().keyboard.size
    )));

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::Home);
}
