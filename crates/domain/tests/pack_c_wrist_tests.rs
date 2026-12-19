mod common;

use common::{aim_at_wrist_button, single_monitor};
use domain::wrist::{wrist_gaze_dot, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, LAUNCHER_BUTTONS, OverlayId,
    WristButtonAction, new_command_buffer,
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
fn wrist_launcher_excludes_switch_monitor() {
    assert_eq!(LAUNCHER_BUTTONS.len(), 4);
    assert!(
        LAUNCHER_BUTTONS
            .iter()
            .all(|b| b.action != WristButtonAction::SwitchMonitor)
    );
    for expected in [
        WristButtonAction::ToggleDesktop,
        WristButtonAction::ResetPose,
        WristButtonAction::ToggleKeyboard,
        WristButtonAction::ToggleQuickSettings,
    ] {
        assert!(LAUNCHER_BUTTONS.iter().any(|b| b.action == expected));
    }
}
