mod common;

use common::{
    aim_at_wrist_uv, ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DeviceRole, FrameInput,
    OverlayId, WallClockKey, WristButtonAction, WristToast, WristView, new_command_buffer,
};
use glam::Vec2;

fn uv_at_y(y: f32) -> Vec2 {
    Vec2::new(0.5, y / domain::WRIST_TEX_HEIGHT as f32)
}

fn setup() -> (AppConfig, AppState, CommandBuffer, ControllerSample) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    (cfg, state, cmds, left)
}

#[test]
fn battery_detail_opens_auto_closes_at_10s_retaps_and_outside_click_close() {
    let (cfg, mut state, mut cmds, left) = setup();
    let clock = WallClockKey::new(1, 1, 0, 0, 0);
    let mut t = 100_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleBatteryDetail,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::BatteryDetail);
    let opened = state.wrist.detail_opened_at_ms.expect("opened timestamp");
    assert_eq!(opened, t);

    let tick_at = |state: &mut AppState, cmds: &mut CommandBuffer, now: u64, right| {
        state.tick_with_clock(&wrist_frame(now, left, right), &cfg, Some(clock), cmds);
    };
    // Moving the ray off the wrist clears the residual button hover once.
    tick_at(&mut state, &mut cmds, opened + 11, ray_missing_all());
    assert_eq!(state.wrist.view, WristView::BatteryDetail);
    tick_at(&mut state, &mut cmds, opened + 9_999, ray_missing_all());
    assert_eq!(state.wrist.view, WristView::BatteryDetail);
    assert_eq!(state.wrist.detail_opened_at_ms, Some(opened));
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    tick_at(&mut state, &mut cmds, opened + 10_000, ray_missing_all());
    assert_eq!(state.wrist.view, WristView::Home);
    assert_eq!(state.wrist.detail_opened_at_ms, None);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    t = opened + 10_010;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleBatteryDetail,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::BatteryDetail);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleBatteryDetail,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::Home);
    assert_eq!(state.wrist.detail_opened_at_ms, None);

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleBatteryDetail,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::BatteryDetail);
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut outside = aim_at_wrist_uv(wrist_world, &cfg, uv_at_y(32.0));
    outside.trigger_value = 0.9;
    tick_at(&mut state, &mut cmds, t + 20, outside);
    assert_eq!(state.wrist.view, WristView::Home);
    assert_eq!(state.wrist.detail_opened_at_ms, None);
}

#[test]
fn hidden_toast_stays_pending_then_shows_for_exactly_6s_when_wrist_appears() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let incoming = WristToast::low_battery(DeviceRole::Hmd, 15);
    let mut input = FrameInput {
        now_ms: 100,
        incoming_toast: Some(incoming),
        ..Default::default()
    };
    state.tick(&input, &cfg, &mut cmds);
    assert!(!state.wrist.visible);
    assert_eq!(state.wrist.pending_toast, Some(incoming));
    assert_eq!(state.wrist.active_toast(), None);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    for now in [1_000_u64, 5_000, 10_000, 20_000] {
        input.now_ms = now;
        input.incoming_toast = None;
        state.tick(&input, &cfg, &mut cmds);
        assert!(!state.wrist.visible);
        assert_eq!(state.wrist.pending_toast, Some(incoming));
        assert_eq!(state.wrist.active_toast(), None);
    }

    let pushed = WristToast::notice("pending");
    state.push_toast(pushed, 20_100);
    assert_eq!(state.wrist.pending_toast, Some(pushed));
    assert_eq!(state.wrist.active_toast(), None);
    input.now_ms = 20_111;
    state.tick(&input, &cfg, &mut cmds);
    assert_eq!(state.wrist.active_toast(), None);

    let left = wrist_left_facing_hmd();
    let mut frame = wrist_frame(20_200, left, ray_missing_all());
    frame.incoming_toast = None;
    state.tick(&frame, &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert!(cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Wrist,
        visible: true,
    }));
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    assert_eq!(state.wrist.active_toast(), Some(pushed));
    assert_eq!(state.wrist.active_toast_started_ms, Some(20_200));

    frame.now_ms = 20_200 + 5_999;
    state.tick(&frame, &cfg, &mut cmds);
    assert_eq!(state.wrist.active_toast(), Some(pushed));
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    frame.now_ms = 20_200 + 6_000;
    state.tick(&frame, &cfg, &mut cmds);
    assert_eq!(state.wrist.active_toast(), None);
    assert_eq!(state.wrist.pending_toast, None);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    let visible_toast = WristToast::notice("now");
    frame.now_ms = 26_211;
    frame.incoming_toast = Some(visible_toast);
    state.tick(&frame, &cfg, &mut cmds);
    assert_eq!(state.wrist.active_toast(), Some(visible_toast));
    assert_eq!(state.wrist.active_toast_started_ms, Some(26_211));
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    frame.incoming_toast = None;
    frame.now_ms = 26_211 + 6_000;
    state.tick(&frame, &cfg, &mut cmds);
    assert_eq!(state.wrist.active_toast(), None);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
}
