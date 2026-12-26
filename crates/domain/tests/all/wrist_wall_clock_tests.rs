use crate::common;

use common::single_monitor;
use domain::wrist::{wrist_gaze_dot, wrist_relative_transform, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, Hand, OverlayId, WallClockKey,
    WristConfig, new_command_buffer,
};
use glam::{Affine3A, Quat, Vec3};

const HMD_POS: Vec3 = Vec3::new(0.0, 1.6, 0.0);
fn hmd_pose() -> Affine3A {
    Affine3A::from_translation(HMD_POS)
}
fn natural_raw_pose() -> Affine3A {
    Affine3A::from_rotation_translation(
        Quat::from_rotation_x(30.0_f32.to_radians()),
        Vec3::new(0.0, 1.3, -0.35),
    )
}
fn natural_left() -> ControllerSample {
    let raw = natural_raw_pose();
    ControllerSample {
        valid: true,
        pose: raw,
        raw_pose: Some(raw),
        ..Default::default()
    }
}
fn frame(now_ms: u64, left: ControllerSample, right: ControllerSample) -> FrameInput {
    FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        hmd_pose: hmd_pose(),
        left,
        right,
        ..Default::default()
    }
}
fn wall_clock(minute: u8) -> WallClockKey {
    WallClockKey::new(12, 21, 1, 12, minute)
}

#[test]
fn natural_wristwatch_default_pose_and_auto_show() {
    let cfg = AppConfig::default();
    assert!(cfg.validate().is_ok());
    let wrist = WristConfig::default();
    assert!(wrist.offset_z > 0.0);
    assert!((wrist.offset_z - 0.06).abs() < 1e-5);
    assert_eq!(wrist.rotation_x_deg, -80.0);
    assert_eq!(wrist.hand, Hand::Left);
    for hand in [Hand::Left, Hand::Right] {
        let mut hand_cfg = wrist;
        hand_cfg.hand = hand;
        let rel = wrist_relative_transform(&hand_cfg);
        let normal = rel.transform_vector3(Vec3::Z).normalize();
        assert!(normal.y > 0.95, "normal.y={} for {hand:?}", normal.y);
        assert!(normal.z > 0.1, "normal.z={} for {hand:?}", normal.z);
        assert!(normal.x.abs() < 1e-5, "normal.x={} for {hand:?}", normal.x);
    }

    // Mild 30-degree wrist tilt at a natural check position shows the watch.
    let raw = natural_raw_pose();
    let left = natural_left();
    let world = wrist_world_transform(raw, &cfg.wrist);
    assert!(wrist_gaze_dot(world, HMD_POS) > 0.9);

    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    state.tick(
        &frame(100, left, ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    assert!(state.wrist.visible);
    assert!(cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Wrist,
        visible: true,
    }));
}

#[test]
fn wrist_redraw_is_driven_by_wall_clock_key_not_monotonic_ms() {
    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut input = frame(100, natural_left(), ControllerSample::default());

    let key34 = wall_clock(34);
    state.tick_with_clock(&input, &cfg, Some(key34), &mut cmds);
    assert!(state.wrist.visible);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    assert_eq!(state.wrist.last_clock_key, Some(key34));

    // Stabilize the initial hover/visibility redraw.
    input.now_ms = 111;
    state.tick_with_clock(&input, &cfg, Some(key34), &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // Monotonic time crosses seconds while the WallClockKey is fixed: no redraw.
    let mut monotonic_redraws = 0usize;
    for now_ms in [1_200_u64, 2_500, 59_000] {
        input.now_ms = now_ms;
        state.tick_with_clock(&input, &cfg, Some(key34), &mut cmds);
        monotonic_redraws += usize::from(cmds.contains(&AppCommand::RedrawWristUi));
    }
    assert_eq!(monotonic_redraws, 0, "now_ms must not trigger wrist redraw");

    // A minute rollover on WallClockKey immediately redraws with an 11ms delta.
    let key35 = wall_clock(35);
    input.now_ms = 59_011;
    state.tick_with_clock(&input, &cfg, Some(key35), &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    assert_eq!(state.wrist.last_clock_key, Some(key35));

    input.now_ms = 59_022;
    state.tick_with_clock(&input, &cfg, Some(key35), &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // Backward wall-clock jumps (NTP/DST) also redraw immediately.
    let key33 = wall_clock(33);
    input.now_ms = 59_033;
    state.tick_with_clock(&input, &cfg, Some(key33), &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    assert_eq!(state.wrist.last_clock_key, Some(key33));

    input.now_ms = 59_044;
    state.tick_with_clock(&input, &cfg, Some(key33), &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
}

#[test]
fn hidden_to_visible_does_not_redraw_after_runtime_clock_sync() {
    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut input = frame(100, natural_left(), ControllerSample::default());
    // Tick 1: hidden -> visible with no pre-tick clock (runtime samples after tick).
    state.tick_with_clock(&input, &cfg, None, &mut cmds);
    assert!(state.wrist.visible);
    let redraws = cmds
        .iter()
        .filter(|c| **c == AppCommand::RedrawWristUi)
        .count();
    assert_eq!(redraws, 1);
    assert_eq!(state.wrist.last_clock_key, None);

    // Runtime post-tick sync stores the current wall-clock key.
    let key34 = wall_clock(34);
    state.wrist.last_clock_key = Some(key34);

    // Tick 2: still visible 11ms later, same key -> no redundant redraw.
    input.now_ms = 111;
    state.tick_with_clock(&input, &cfg, Some(key34), &mut cmds);
    assert!(state.wrist.visible && !cmds.contains(&AppCommand::RedrawWristUi));

    // Tick 3: next minute arrives -> redraw and key updates.
    let key35 = wall_clock(35);
    input.now_ms = 122;
    state.tick_with_clock(&input, &cfg, Some(key35), &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    assert_eq!(state.wrist.last_clock_key, Some(key35));
}
