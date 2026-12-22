#![allow(dead_code)]

use domain::wrist::{wrist_gaze_dot, wrist_relative_transform, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, DeviceRole, Hand, InteractionMode,
    OverlayId, new_command_buffer,
};
use glam::{Affine3A, EulerRot, Quat, Vec2, Vec3};

use super::common::{aim_at_wrist_uv, single_monitor, wrist_frame};

fn left_holder() -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(
            Quat::from_rotation_x(120.0_f32.to_radians()),
            Vec3::new(0.5, 0.5, 0.5),
        ),
        raw_pose: Some(Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4))),
        ..Default::default()
    }
}

pub fn run_wrist_grab(hide_desktop: bool, mut cfg: AppConfig) {
    cfg.input.grab_smoothing = 0.0;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    super::common::ensure_window_zero(&mut state, &mut cmds);
    let left = left_holder();
    state.tick(
        &wrist_frame(100, left, ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    assert!(state.wrist.visible, "wrist must be visible before grab");
    if hide_desktop {
        let mut toggle = left;
        toggle.toggle_overlay = true;
        state.tick(
            &wrist_frame(110, toggle, ControllerSample::default()),
            &cfg,
            &mut cmds,
        );
        toggle.toggle_overlay = false;
        state.tick(
            &wrist_frame(120, toggle, ControllerSample::default()),
            &cfg,
            &mut cmds,
        );
        assert!(!state.desktop_visible);
        assert_eq!(state.mode, InteractionMode::Hidden);
    }

    let raw = left.raw_pose.expect("raw pose");
    let wrist_world = wrist_world_transform(raw, &cfg.wrist);
    let mut right = aim_at_wrist_uv(wrist_world, &cfg, Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    let mut t = if hide_desktop { 200 } else { 130 };
    state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
    assert!(
        matches!(
            state.mode,
            InteractionMode::Grabbing {
                hand: Hand::Right,
                target: OverlayId::Wrist,
                ..
            }
        ),
        "mode={:?}",
        state.mode
    );
    assert!(state.wrist.visible);

    let before = state.config.wrist;
    let rot = Quat::from_euler(
        EulerRot::YXZ,
        150.0_f32.to_radians(),
        20.0_f32.to_radians(),
        15.0_f32.to_radians(),
    );
    right.pose = Affine3A::from_rotation_translation(rot, Vec3::new(0.0, 0.0, -1.5));
    let mut last_rel = None;
    for _ in 0..2 {
        t += 11;
        state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::Grabbing {
                hand: Hand::Right,
                target: OverlayId::Wrist,
                ..
            }
        ));
        for cmd in &cmds {
            if let AppCommand::SetOverlayTransformTrackedDevice {
                target: OverlayId::Wrist,
                role,
                transform,
            } = *cmd
            {
                assert_eq!(role, DeviceRole::LeftController);
                last_rel = Some(transform);
            }
        }
    }
    let emitted = last_rel.expect("wrist transform command");
    let expected_rel = wrist_relative_transform(&state.config.wrist);
    assert!((emitted.translation - expected_rel.translation).length() < 1e-4);
    assert!((emitted.matrix3.z_axis - expected_rel.matrix3.z_axis).length() < 1e-4);

    let after = state.config.wrist;
    assert!((after.offset_x - before.offset_x).abs() > 1e-3);
    assert!((after.offset_y - before.offset_y).abs() > 1e-3);
    assert!((after.offset_z - before.offset_z).abs() > 1e-3);
    assert!((after.rotation_x_deg - before.rotation_x_deg).abs() > 1e-3);
    assert!((after.rotation_y_deg - before.rotation_y_deg).abs() > 1e-3);
    assert!((after.rotation_z_deg - before.rotation_z_deg).abs() > 1e-3);
    assert!(
        state.config.validate().is_ok(),
        "invalid config: {:?}",
        state.config.validate()
    );

    // With wrist normal rotated away from HMD, visibility override must keep it shown.
    let world = wrist_world_transform(raw, &state.config.wrist);
    let dot = wrist_gaze_dot(world, Vec3::ZERO);
    assert!(
        dot < cfg.wrist.hide_angle_deg.to_radians().cos(),
        "precondition angled away: dot={dot}"
    );
    assert!(state.wrist.visible);
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: false
        }
    )));

    right.grab_pressed = false;
    t += 11;
    state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
    assert!(
        !matches!(state.mode, InteractionMode::Grabbing { .. }),
        "mode={:?}",
        state.mode
    );
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));
}
