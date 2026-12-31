use crate::common;
use crate::common::settings_support::{find_settings_hit, tap_settings};

use common::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::settings::{SettingId, SettingsHitTarget};
use domain::{AppCommand, AppState, DeviceRole, WristButtonAction, WristToast, new_command_buffer};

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

    // 2. Settings language segment tap must redraw all 3 satellites.
    let mut now = 500_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut now,
        &mut cmds,
    );
    assert!(state.settings.visible);
    let uv = find_settings_hit(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        |hit| hit == SettingsHitTarget::Segment(SettingId::UiLanguage, 0),
    )
    .expect("Ja language segment");
    let mut recorded = tap_settings(&mut state, &cfg, left, &mut now, &mut cmds, uv);
    now += 11;
    state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
    recorded.extend_from_slice(&cmds);
    assert_eq!(
        state.config.ui.language,
        domain::Language::Ja,
        "segment must toggle En back to Ja"
    );
    assert!(recorded.contains(&AppCommand::RedrawSettings));
    assert!(recorded.contains(&AppCommand::SaveConfigAsync));
    assert!(recorded.contains(&AppCommand::RedrawWristMedia));
    assert!(recorded.contains(&AppCommand::RedrawWristBattery));
    assert!(recorded.contains(&AppCommand::RedrawWristToast));
}
