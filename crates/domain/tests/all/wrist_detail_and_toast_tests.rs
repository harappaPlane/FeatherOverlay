use crate::common;

use common::{
    aim_at_wrist_uv, ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, OverlayId, WristButtonAction,
    WristToast, WristView, new_command_buffer,
};
use glam::Vec2;

fn setup() -> (AppConfig, AppState, CommandBuffer, ControllerSample) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    (cfg, state, cmds, left)
}

#[test]
fn battery_detail_button_toggles_satellite_without_autoclose_or_outside_close() {
    let (cfg, mut state, mut cmds, left) = setup();
    let mut t = 100_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleBatteryDetail,
        &mut t,
        &mut cmds,
    );
    assert!(state.wrist.battery_open);
    assert_eq!(state.wrist.view, WristView::Home);

    // Long elapsed time must not auto-close the battery satellite.
    for _ in 0..12 {
        t += 1_000;
        state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
        assert!(state.wrist.battery_open, "auto-closed at now_ms={t}");
    }

    // Trigger press/hold/release outside any button must not close it either.
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut outside = aim_at_wrist_uv(wrist_world, &cfg, Vec2::new(0.5, 10.0 / 544.0));
    for trig in [0.9_f32, 0.9, 0.0] {
        outside.trigger_value = trig;
        t += 20;
        state.tick(&wrist_frame(t, left, outside), &cfg, &mut cmds);
        assert!(state.wrist.battery_open);
    }

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleBatteryDetail,
        &mut t,
        &mut cmds,
    );
    assert!(!state.wrist.battery_open);
    assert_eq!(state.wrist.view, WristView::Home);
}

#[test]
fn hidden_toasts_queue_without_expiry_then_show_when_wrist_appears() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let incoming = WristToast::low_battery(domain::DeviceRole::Hmd, 15);
    let mut input = domain::FrameInput {
        now_ms: 100,
        incoming_toast: Some(incoming),
        ..Default::default()
    };
    state.tick(&input, &cfg, &mut cmds);
    assert!(!state.wrist.visible);
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(incoming)
    );
    for now in [1_000_u64, 5_000, 10_000, 20_000, 600_000] {
        input.now_ms = now;
        input.incoming_toast = None;
        state.tick(&input, &cfg, &mut cmds);
        assert!(!state.wrist.visible);
        assert_eq!(state.wrist.toast_list.len(), 1, "now_ms={now}");
        assert_eq!(
            state.wrist.toast_list.entry_at(0).map(|e| e.toast),
            Some(incoming)
        );
    }

    let pushed = WristToast::notice("pending");
    state.wrist.push_toast(pushed, 20_100);
    assert_eq!(state.wrist.toast_list.len(), 2);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(pushed)
    );
    assert_eq!(
        state.wrist.toast_list.entry_at(1).map(|e| e.toast),
        Some(incoming)
    );

    let left = wrist_left_facing_hmd();
    let mut t = 600_011_u64;
    let mut redrew = false;
    let mut shown = false;
    for _ in 0..20 {
        let frame = wrist_frame(t, left, ray_missing_all());
        state.tick(&frame, &cfg, &mut cmds);
        assert!(state.wrist.visible);
        redrew |= cmds.contains(&AppCommand::RedrawWristToast);
        shown |= cmds.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::WristToast,
            visible: true,
        });
        t += 11;
    }
    assert!(
        redrew,
        "toast texture was never redrawn after wrist appeared"
    );
    assert!(shown, "toast overlay was never shown after wrist appeared");
    assert_eq!(state.wrist.toast_list.len(), 2);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(pushed)
    );
    assert_eq!(
        state.wrist.toast_list.entry_at(1).map(|e| e.toast),
        Some(incoming)
    );

    // No auto-expire after a further long delay while visible.
    for _ in 0..60 {
        t += 10_000;
        state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
        assert_eq!(state.wrist.toast_list.len(), 2, "now_ms={t}");
    }
}
