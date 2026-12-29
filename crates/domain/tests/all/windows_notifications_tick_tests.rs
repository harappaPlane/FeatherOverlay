use crate::common;

use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, FrameInput, Hand, HapticKind, OverlayId, WallClockKey,
    WristToast, emit_notification_haptic, new_command_buffer,
};

#[test]
fn remove_by_os_id_via_frame_input_updates_state_and_redraws() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let clock = WallClockKey::new(12, 29, 2, 12, 0);

    let incoming = FrameInput {
        now_ms: 1_000,
        dt_secs: 1.0 / 90.0,
        left,
        right: ray_missing_all(),
        incoming_toast: Some(WristToast::windows(55)),
        ..Default::default()
    };
    state.tick_with_clock(&incoming, &cfg, Some(clock), &mut cmds);
    assert_eq!(state.wrist.toast_list.len(), 1);

    let mut removal = wrist_frame(1_050, left, ray_missing_all());
    removal.removed_os_toast_id = Some(55);
    state.tick_with_clock(&removal, &cfg, Some(clock), &mut cmds);
    assert!(state.wrist.toast_list.is_empty());
    assert!(
        cmds.contains(&AppCommand::RedrawWristToast)
            || cmds.contains(&AppCommand::SetOverlayVisible {
                target: OverlayId::WristToast,
                visible: false,
            })
    );
}

#[test]
fn notification_haptics_respect_config_flags_and_fire_while_hidden() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.input.haptics_enabled = true;
    cfg.input.haptics_intensity = 0.0; // Independent from notification intensity.
    cfg.notifications.enabled = true;
    cfg.notifications.haptics_intensity = 0.40;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();

    let hidden = FrameInput {
        now_ms: 500,
        dt_secs: 1.0 / 90.0,
        incoming_toast: Some(WristToast::windows(7)),
        ..Default::default()
    };
    state.tick(&hidden, &cfg, &mut cmds);
    assert!(!state.wrist.visible);
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert!(cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Left,
        kind: HapticKind::Notification,
    }));

    // Disabled notification haptics (0.0) suppresses haptic via tick while keeping toast.
    cfg.notifications.haptics_intensity = 0.0;
    let mut zero_state = AppState::new(cfg, single_monitor());
    let hidden_zero = FrameInput {
        now_ms: 520,
        dt_secs: 1.0 / 90.0,
        incoming_toast: Some(WristToast::windows(9)),
        ..Default::default()
    };
    zero_state.tick(&hidden_zero, &cfg, &mut cmds);
    assert_eq!(zero_state.wrist.toast_list.len(), 1);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::TriggerHaptic { .. }))
    );
    cmds.clear();
    emit_notification_haptic(&zero_state, Hand::Left, &mut cmds);
    assert!(cmds.is_empty());

    // Global haptics mute suppresses notification haptic via tick while keeping toast.
    cfg.notifications.haptics_intensity = 0.80;
    cfg.input.haptics_enabled = false;
    let mut muted_state = AppState::new(cfg, single_monitor());
    let hidden_muted = FrameInput {
        now_ms: 540,
        dt_secs: 1.0 / 90.0,
        incoming_toast: Some(WristToast::windows(10)),
        ..Default::default()
    };
    muted_state.tick(&hidden_muted, &cfg, &mut cmds);
    assert_eq!(muted_state.wrist.toast_list.len(), 1);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::TriggerHaptic { .. }))
    );
    cmds.clear();
    emit_notification_haptic(&muted_state, Hand::Left, &mut cmds);
    assert!(cmds.is_empty());

    // notifications.enabled = false skips incoming Windows toast and haptic.
    cfg.input.haptics_enabled = true;
    cfg.notifications.enabled = false;
    muted_state = AppState::new(cfg, single_monitor());
    let blocked_in = FrameInput {
        now_ms: 600,
        dt_secs: 1.0 / 90.0,
        incoming_toast: Some(WristToast::windows(8)),
        ..Default::default()
    };
    muted_state.tick(&blocked_in, &cfg, &mut cmds);
    assert!(muted_state.wrist.toast_list.is_empty());
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::TriggerHaptic { .. }))
    );
}

#[test]
fn wrist_reshow_and_minute_boundary_redraw_active_toast() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let clock0 = WallClockKey::new(12, 29, 2, 12, 0);
    let clock1 = WallClockKey::new(12, 29, 2, 12, 1);

    let first = FrameInput {
        now_ms: 1_000,
        dt_secs: 1.0 / 90.0,
        left,
        right: ray_missing_all(),
        incoming_toast: Some(WristToast::windows(42)),
        ..Default::default()
    };
    state.tick_with_clock(&first, &cfg, Some(clock0), &mut cmds);
    assert!(state.wrist.visible);

    // Hide wrist, then show again -> must redraw toast overlay.
    let hide = FrameInput {
        now_ms: 2_000,
        ..Default::default()
    };
    state.tick_with_clock(&hide, &cfg, Some(clock0), &mut cmds);
    assert!(!state.wrist.visible);
    state.tick_with_clock(
        &wrist_frame(3_000, left, ray_missing_all()),
        &cfg,
        Some(clock0),
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::RedrawWristToast));

    // Crossing a minute boundary while visible redraws active toast.
    state.tick_with_clock(
        &wrist_frame(61_500, left, ray_missing_all()),
        &cfg,
        Some(clock1),
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::RedrawWristToast));
}

#[allow(dead_code)]
fn _check_cfg_type(_: &AppConfig) {}
