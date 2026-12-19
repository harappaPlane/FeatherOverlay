mod common;

use common::{aim_at_wrist_button, single_monitor};
use domain::AppCommand::RedrawWristUi;
use domain::wrist::{wrist_gaze_dot, wrist_relative_transform, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, Hand, OverlayId,
    WristButtonAction, WristConfig, new_command_buffer,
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

#[test]
fn wrist_authority_uses_raw_pose_for_gaze_raycast_and_action() {
    let cfg = AppConfig::default();
    assert!(cfg.validate().is_ok());
    let raw_pose = natural_raw_pose();
    let tip_pose = Affine3A::from_rotation_translation(
        Quat::from_rotation_x(-90.0_f32.to_radians()),
        Vec3::new(0.08, 1.28, -0.37),
    );

    // Sanity: raw anchoring faces the HMD, while the tip pose alone would not.
    let raw_world = wrist_world_transform(raw_pose, &cfg.wrist);
    let tip_world = wrist_world_transform(tip_pose, &cfg.wrist);
    let show_cos = cfg.wrist.show_angle_deg.to_radians().cos();
    assert!(wrist_gaze_dot(raw_world, HMD_POS) > show_cos);
    assert!(wrist_gaze_dot(tip_world, HMD_POS) < show_cos);

    let left = ControllerSample {
        valid: true,
        pose: tip_pose,
        raw_pose: Some(raw_pose),
        ..Default::default()
    };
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

    // Stays visible across consecutive ticks anchored to raw_pose.
    state.tick(
        &frame(111, left, ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    assert!(state.wrist.visible);

    // Aiming the opposite hand's tip pose at the raw-anchored wrist hits a button.
    let action = WristButtonAction::ToggleQuickSettings;
    let mut right = aim_at_wrist_button(raw_world, &cfg, action, false);
    let mut now_ms = 122_u64;
    for trig in [0.9_f32, 0.9, 0.0] {
        right.trigger_value = trig;
        now_ms += 11;
        state.tick(&frame(now_ms, left, right), &cfg, &mut cmds);
        if trig > 0.5 {
            assert_eq!(state.wrist.hovered_btn, Some(action));
            assert_eq!(state.wrist.pressed_btn, Some(action));
            assert!(!state.wrist.quick_settings_open);
        }
    }
    assert!(state.wrist.quick_settings_open);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
}

#[test]
fn wrist_anchor_pose_falls_back_to_tip_when_raw_is_none() {
    let tip_pose =
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::new(1.0, 1.2, -0.5));
    let raw_pose = natural_raw_pose();
    let with_raw = ControllerSample {
        valid: true,
        pose: tip_pose,
        raw_pose: Some(raw_pose),
        ..Default::default()
    };
    assert_eq!(with_raw.wrist_anchor_pose(), raw_pose);

    let without_raw = ControllerSample {
        valid: true,
        pose: tip_pose,
        raw_pose: None,
        ..Default::default()
    };
    assert_eq!(without_raw.wrist_anchor_pose(), tip_pose);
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
fn wrist_redraw_is_driven_by_wall_clock_not_monotonic_ms() {
    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut input = frame(100, natural_left(), ControllerSample::default());

    state.tick_with_clock(&input, &cfg, Some(3600), &mut cmds);
    assert!(state.wrist.visible);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    // Stabilize the initial hover/visibility redraw.
    input.now_ms = 111;
    state.tick_with_clock(&input, &cfg, Some(3600), &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // Monotonic time crosses several 1s boundaries while wall clock is fixed.
    let mut monotonic_redraws = 0usize;
    for now_ms in [1200_u64, 2500] {
        input.now_ms = now_ms;
        state.tick_with_clock(&input, &cfg, Some(3600), &mut cmds);
        monotonic_redraws += usize::from(cmds.contains(&AppCommand::RedrawWristUi));
    }
    assert_eq!(monotonic_redraws, 0, "now_ms must not trigger wrist redraw");

    // A 1s wall-clock tick immediately redraws even with an 11ms monotonic delta.
    input.now_ms = 2511;
    state.tick_with_clock(&input, &cfg, Some(3601), &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    input.now_ms = 2522;
    state.tick_with_clock(&input, &cfg, Some(3601), &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // Backward wall-clock jumps (NTP/DST) also redraw immediately.
    input.now_ms = 2533;
    state.tick_with_clock(&input, &cfg, Some(3599), &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    input.now_ms = 2544;
    state.tick_with_clock(&input, &cfg, Some(3599), &mut cmds);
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
    let redraws = cmds.iter().filter(|c| **c == RedrawWristUi).count();
    assert_eq!(redraws, 1);
    assert_eq!(state.wrist.last_clock_sec, None);

    // Runtime post-tick sync stores the current wall-clock second.
    state.wrist.last_clock_sec = Some(45296);

    // Tick 2: still visible 11ms later, same wall-clock second -> no redundant redraw.
    input.now_ms = 111;
    state.tick_with_clock(&input, &cfg, Some(45296), &mut cmds);
    assert!(state.wrist.visible && !cmds.contains(&AppCommand::RedrawWristUi));
}
