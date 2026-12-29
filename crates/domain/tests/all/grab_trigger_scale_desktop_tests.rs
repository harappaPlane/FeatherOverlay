use crate::grab_scale_test_support::{
    affine_close, approx, base_cfg, enter_desktop_scale, haptic_count, has_width, push_pose,
    save_count, setup_desktop_single, start_desktop_grab, tick_right, width_count,
};
use domain::{
    AppCommand, ControllerSample, Hand, HapticKind, InteractionMode, OverlayId,
    desktop_bar_relative_pose, math,
};
use glam::{Vec2, Vec3};

fn grabbing_dist(state: &domain::AppState) -> f32 {
    match state.mode {
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            current_dist,
            ..
        } => current_dist,
        other => panic!("expected desktop grab, got {other:?}"),
    }
}

#[test]
fn desktop_scale_push_pull_reversible_with_frozen_pose_and_followers() {
    let (cfg, mut state, mut cmds, mut t) = setup_desktop_single(base_cfg());
    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    tick_right(&mut state, &cfg, &mut cmds, &mut t, toggle);
    tick_right(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        ControllerSample::default(),
    );
    assert!(state.keyboard_visible);
    let kb_before = state.keyboard_pose;
    let win_before = *state.window(0).unwrap();
    let start_diag = cfg.display.diagonal_meters;
    let mut right = start_desktop_grab(&mut state, &cfg, &mut cmds, &mut t);
    enter_desktop_scale(&mut state, &cfg, &mut cmds, &mut t, &mut right);
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    assert_eq!(save_count(&cmds), 0);
    let start_pos = Vec3::from(right.pose.translation);
    let axis = (Vec3::from(win_before.pose.translation) - start_pos).normalize();
    let dist_before = grabbing_dist(&state);
    for _ in 0..2 {
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(
            haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
            0
        );
        assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 0);
    }
    assert!(state.window(0).unwrap().custom_diagonal_meters.is_none());

    right.stick = Vec2::new(0.0, 1.0);
    push_pose(&mut right, start_pos, axis, 0.1);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let expected = start_diag * (cfg.input.grab_scale_speed * 0.1).exp();
    let expected_size = math::size_from_diagonal(expected, 1920, 1080).unwrap();
    let win = *state.window(0).unwrap();
    assert!(approx(win.custom_diagonal_meters.unwrap(), expected, 1e-4));
    assert!(approx(win.size.0, expected_size.0, 1e-4));
    assert!(approx(win.size.1, expected_size.1, 1e-4));
    assert_eq!(win.pose, win_before.pose);
    let expected_bar = desktop_bar_relative_pose(win.pose, win.size.1);
    assert!(affine_close(win.bar_pose, expected_bar, 1e-4));
    assert!(has_width(&cmds, OverlayId::Desktop(0), expected_size.0));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(0),
            transform,
        } if affine_close(*transform, expected_bar, 1e-4)
    )));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Desktop(0),
            ..
        }
    )));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Keyboard,
            transform,
        } if *transform == state.keyboard_pose
    )));
    assert_ne!(state.keyboard_pose, kb_before);
    assert_eq!(save_count(&cmds), 0);
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
        0
    );
    assert!(approx(grabbing_dist(&state), dist_before, 1e-6));

    for _ in 0..3 {
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 0);
        assert!(approx(
            state.window(0).unwrap().custom_diagonal_meters.unwrap(),
            expected,
            1e-5
        ));
    }

    push_pose(&mut right, start_pos, axis, 0.0);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let restored = *state.window(0).unwrap();
    assert!(approx(
        restored.custom_diagonal_meters.unwrap(),
        start_diag,
        1e-5
    ));
    assert!(approx(restored.size.0, win_before.size.0, 1e-4));
    assert!(approx(restored.size.1, win_before.size.1, 1e-4));
    assert!(has_width(&cmds, OverlayId::Desktop(0), win_before.size.0));

    push_pose(&mut right, start_pos, axis, -0.1);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let shrunk = *state.window(0).unwrap();
    let expected_shrink = start_diag * (cfg.input.grab_scale_speed * -0.1).exp();
    assert!(approx(
        shrunk.custom_diagonal_meters.unwrap(),
        expected_shrink,
        1e-4
    ));
    assert!(shrunk.size.0 < win_before.size.0);
    assert_eq!(save_count(&cmds), 0);
}

#[test]
fn desktop_trigger_release_reanchors_without_warp() {
    let (cfg, mut state, mut cmds, mut t) = setup_desktop_single(base_cfg());
    let mut right = start_desktop_grab(&mut state, &cfg, &mut cmds, &mut t);
    enter_desktop_scale(&mut state, &cfg, &mut cmds, &mut t, &mut right);
    let start_pos = Vec3::from(right.pose.translation);
    let win_pose = state.window(0).unwrap().pose;
    let axis = (Vec3::from(win_pose.translation) - start_pos).normalize();
    push_pose(&mut right, start_pos, axis, 0.1);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let resized_diag = state.window(0).unwrap().custom_diagonal_meters.unwrap();
    let pose_after_scale = state.window(0).unwrap().pose;

    right.trigger_value = 0.0;
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: None,
            ..
        }
    ));
    assert_eq!(state.window(0).unwrap().pose, pose_after_scale);
    assert_eq!(save_count(&cmds), 0);
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Desktop(0),
            ..
        }
    )));

    for _ in 0..2 {
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(state.window(0).unwrap().pose, pose_after_scale);
    }

    let delta = Vec3::new(0.05, 0.04, 0.0);
    right.pose.translation = (Vec3::from(right.pose.translation) + delta).into();
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let moved = state.window(0).unwrap();
    let moved_delta = Vec3::from(moved.pose.translation) - Vec3::from(pose_after_scale.translation);
    assert!(
        (moved_delta - delta).length() < 1e-4,
        "delta={moved_delta:?}"
    );
    assert!(approx(
        moved.custom_diagonal_meters.unwrap(),
        resized_diag,
        1e-6
    ));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Desktop(0),
            ..
        }
    )));
    assert_eq!(save_count(&cmds), 0);
}
