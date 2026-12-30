use crate::common;

use common::{aim_at_wrist_button, single_monitor};
use domain::wrist::{wrist_gaze_dot, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, DOCK_BUTTONS, FrameInput, OverlayId,
    WristButtonAction, WristView, new_command_buffer,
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
    let mut right = aim_at_wrist_button(raw_world, &cfg, action, WristView::Home);
    let mut now_ms = 122_u64;
    for trig in [0.9_f32, 0.9, 0.0] {
        right.trigger_value = trig;
        now_ms += 11;
        state.tick(&frame(now_ms, left, right), &cfg, &mut cmds);
        if trig > 0.5 {
            assert_eq!(state.wrist.hovered_btn, Some(action));
            assert_eq!(state.wrist.pressed_btn, Some(action));
            assert_eq!(state.wrist.view, WristView::Home);
        }
    }
    assert_eq!(state.wrist.view, WristView::QuickSettings);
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
fn dock_has_six_fixed_buttons_and_excludes_switch_monitor() {
    assert_eq!(DOCK_BUTTONS.len(), 6);
    assert!(DOCK_BUTTONS.iter().all(|b| b.width == 72 && b.height == 80));
    let expected = [
        (WristButtonAction::AddWindow, 15_u32),
        (WristButtonAction::ToggleDesktop, 97),
        (WristButtonAction::ToggleKeyboard, 179),
        (WristButtonAction::ResetPose, 261),
        (WristButtonAction::ToggleMediaPlayer, 343),
        (WristButtonAction::ToggleQuickSettings, 425),
    ];
    for (action, x) in expected {
        let def = DOCK_BUTTONS
            .iter()
            .find(|b| b.action == action)
            .expect("missing dock action");
        assert_eq!((def.x, def.y, def.width, def.height), (x, 332, 72, 80));
    }
    for (i, a) in DOCK_BUTTONS.iter().enumerate() {
        for b in DOCK_BUTTONS.iter().skip(i + 1) {
            let overlap = a.x < b.x + b.width
                && a.x + a.width > b.x
                && a.y < b.y + b.height
                && a.y + a.height > b.y;
            assert!(!overlap, "dock buttons {} and {} overlap", a.label, b.label);
        }
    }
}
