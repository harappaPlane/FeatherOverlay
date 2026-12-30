use crate::common;

use common::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, DeviceRole, OverlayId, WristButtonAction, WristToast, new_command_buffer,
};

fn open_all_satellites(
    state: &mut AppState,
    cfg: &domain::AppConfig,
    cmds: &mut domain::CommandBuffer,
) {
    let left = wrist_left_facing_hmd();
    state.wrist.media_open = true;
    state.wrist.battery_open = true;
    state
        .wrist
        .push_toast(WristToast::low_battery(DeviceRole::Hmd, 15), 100);
    for i in 0..20_u64 {
        state.tick(
            &wrist_frame(100 + i * 11, left, ray_missing_all()),
            cfg,
            cmds,
        );
    }
    assert!(state.wrist.media_anim.overlay_visible);
    assert!(state.wrist.battery_anim.overlay_visible);
    assert!(state.wrist.toast_anim.overlay_visible);
}

#[test]
fn language_toggle_and_hot_reload_redraw_all_three_satellites() {
    let mut cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    open_all_satellites(&mut state, &cfg, &mut cmds);

    // 1. Hot-reload language change must redraw all 3 satellites.
    cfg.ui.language = cfg.ui.language.toggle();
    state.tick(&wrist_frame(400, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristMedia));
    assert!(cmds.contains(&AppCommand::RedrawWristBattery));
    assert!(cmds.contains(&AppCommand::RedrawWristToast));

    // 2. QuickSettings ToggleLanguage tap must redraw all 3 satellites.
    let mut now = 500_u64;
    let qs_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut now,
        &mut cmds,
    );
    assert!(!qs_cmds.is_empty());
    let lang_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleLanguage,
        &mut now,
        &mut cmds,
    );
    assert!(lang_cmds.contains(&AppCommand::RedrawWristUi));
    assert!(lang_cmds.contains(&AppCommand::RedrawWristMedia));
    assert!(lang_cmds.contains(&AppCommand::RedrawWristBattery));
    assert!(lang_cmds.contains(&AppCommand::RedrawWristToast));
    assert!(
        lang_cmds.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: true,
        }) || state.wrist.visible
    );
}
