use crate::common;

use common::satellite_support::{
    aim_at_overlay_uv, satellite_size_meters, satellite_world_from_cmds, settle_satellite, uv_px,
};
use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, DeviceRole, FrameInput, Hand, HapticKind, MediaTickState, OverlayId,
    WristToast, new_command_buffer,
};

#[test]
fn scroll_action_hand_active_on_battery_and_toast_hover() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
    state.wrist.battery_open = true;
    state
        .wrist
        .push_toast(WristToast::low_battery(DeviceRole::Hmd, 10), now);

    let mut bat_world = None;
    let mut toast_world = None;
    for _ in 0..20 {
        now += 11;
        state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
        if let Some(w) = satellite_world_from_cmds(&cmds, OverlayId::WristBattery, left.pose) {
            bat_world = Some(w);
        }
        if let Some(w) = satellite_world_from_cmds(&cmds, OverlayId::WristToast, left.pose) {
            toast_world = Some(w);
        }
    }

    let bat_aim = aim_at_overlay_uv(
        bat_world.expect("battery world"),
        satellite_size_meters(OverlayId::WristBattery, &cfg),
        uv_px(212.0, 212.0, 424.0, 424.0),
    );
    now += 11;
    state.tick(&wrist_frame(now, left, bat_aim), &cfg, &mut cmds);
    assert_eq!(state.scroll_action_hand(), Some(Hand::Right));

    let toast_aim = aim_at_overlay_uv(
        toast_world.expect("toast world"),
        satellite_size_meters(OverlayId::WristToast, &cfg),
        uv_px(200.0, 120.0, 424.0, 468.0),
    );
    now += 11;
    state.tick(&wrist_frame(now, left, toast_aim), &cfg, &mut cmds);
    assert_eq!(state.scroll_action_hand(), Some(Hand::Right));
}

#[test]
fn media_visible_startup_emits_redraw_before_show_even_without_session() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = true;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();

    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);

    let redraw_idx = cmds
        .iter()
        .position(|c| *c == AppCommand::RedrawWristMedia)
        .expect("RedrawWristMedia must fire when media starts open without session");
    let show_idx = cmds
        .iter()
        .position(|c| {
            *c == AppCommand::SetOverlayVisible {
                target: OverlayId::WristMedia,
                visible: true,
            }
        })
        .expect("SetOverlayVisible(WristMedia, true) must fire");
    assert!(
        redraw_idx < show_idx,
        "RedrawWristMedia must precede SetOverlayVisible(true)"
    );
}

#[test]
fn wrist_hand_switch_reemits_satellite_transforms_for_new_role() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = true;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
    let mut media_world = None;
    settle_satellite(
        &mut state,
        &cfg,
        left,
        &mut now,
        &mut cmds,
        OverlayId::WristMedia,
        &mut media_world,
    );

    cfg.wrist.hand = Hand::Right;
    now += 11;
    let input = FrameInput {
        now_ms: now,
        dt_secs: 1.0 / 90.0,
        left: ray_missing_all(),
        right: left,
        ..Default::default()
    };
    state.tick(&input, &cfg, &mut cmds);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::WristMedia,
            role: DeviceRole::RightController,
            ..
        }
    )));
}

#[test]
fn seek_bar_hover_jitter_emits_single_haptic_and_redraw() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = true;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    let media = MediaTickState {
        generation: 1,
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 10,
        duration_secs: 100,
    };
    let mut world = None;
    state.tick(
        &FrameInput {
            now_ms: now,
            dt_secs: 1.0 / 90.0,
            left,
            right: ray_missing_all(),
            media,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    settle_satellite(
        &mut state,
        &cfg,
        left,
        &mut now,
        &mut cmds,
        OverlayId::WristMedia,
        &mut world,
    );
    let size = satellite_size_meters(OverlayId::WristMedia, &cfg);
    let w = world.expect("media world");

    let aim1 = aim_at_overlay_uv(w, size, uv_px(200.0, 96.0, 512.0, 116.0));
    now += 11;
    state.tick(
        &FrameInput {
            now_ms: now,
            dt_secs: 1.0 / 90.0,
            left,
            right: aim1,
            media,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Right,
        kind: HapticKind::HoverTick,
    }));
    assert!(cmds.contains(&AppCommand::RedrawWristMedia));

    let aim2 = aim_at_overlay_uv(w, size, uv_px(203.0, 96.0, 512.0, 116.0));
    now += 11;
    state.tick(
        &FrameInput {
            now_ms: now,
            dt_secs: 1.0 / 90.0,
            left,
            right: aim2,
            media,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(!cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Right,
        kind: HapticKind::HoverTick,
    }));
    assert!(!cmds.contains(&AppCommand::RedrawWristMedia));
}
