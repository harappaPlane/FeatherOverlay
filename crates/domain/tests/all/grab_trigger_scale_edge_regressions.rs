use crate::common::ray_aimed_at_desktop;
use crate::grab_scale_test_support::{
    approx, base_cfg, enter_desktop_scale, haptic_count, push_pose, setup_desktop_single,
    start_desktop_grab, tick_right, width_count,
};
use domain::{
    AppCommand, Hand, HapticKind, InteractionMode, OverlayId, desktop_bar_relative_pose, math,
};
use glam::{Vec2, Vec3};

#[test]
fn drag_to_grab_override_ignores_held_trigger_until_release_and_repress() {
    let (cfg, mut state, mut cmds, mut t) = setup_desktop_single(base_cfg());
    let mut right = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(matches!(state.mode, InteractionMode::Hovering { .. }));
    right.trigger_value = 0.9;
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(matches!(
        state.mode,
        InteractionMode::ClickingOrDragging {
            target: OverlayId::Desktop(0),
            ..
        }
    ));
    let size_before = state.window(0).expect("window 0").size;
    right.grab_pressed = true;
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: None,
            ..
        }
    ));

    let pose_before = state.window(0).expect("window 0").pose;
    let delta = Vec3::new(0.05, 0.04, 0.0);
    right.pose.translation = (Vec3::from(right.pose.translation) + delta).into();
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: None,
            ..
        }
    ));
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
        0
    );
    assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 0);
    let win = *state.window(0).expect("window 0");
    assert_eq!(win.size, size_before);
    let moved = Vec3::from(win.pose.translation) - Vec3::from(pose_before.translation);
    assert!((moved - delta).length() < 1e-4, "moved={moved:?}");
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Desktop(0),
            ..
        }
    )));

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
    right.trigger_value = 0.9;
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: Some(_),
            ..
        }
    ));
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    let start_pos = Vec3::from(right.pose.translation);
    let win_pose = state.window(0).expect("window 0").pose;
    let axis = (Vec3::from(win_pose.translation) - start_pos).normalize();
    let before = state
        .window(0)
        .expect("window 0")
        .custom_diagonal_meters
        .unwrap_or(cfg.display.diagonal_meters);
    push_pose(&mut right, start_pos, axis, 0.1);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let scaled = state
        .window(0)
        .expect("window 0")
        .custom_diagonal_meters
        .expect("scaled window must be custom");
    assert!(scaled > before);
    assert!(width_count(&cmds, OverlayId::Desktop(0)) > 0);
}

#[test]
fn initial_at_bound_desktop_scale_suppresses_spurious_edge_haptic() {
    for (bound, push_delta) in [(10.0_f32, 0.5_f32), (0.2_f32, -0.5_f32)] {
        let (cfg, mut state, mut cmds, mut t) = setup_desktop_single(base_cfg());
        let size = math::size_from_diagonal(bound, 1920, 1080).unwrap();
        let win = state.window_mut(0).expect("window 0");
        win.custom_diagonal_meters = Some(bound);
        win.size = size;
        win.bar_pose = desktop_bar_relative_pose(win.pose, size.1);
        let mut right = start_desktop_grab(&mut state, &cfg, &mut cmds, &mut t);
        enter_desktop_scale(&mut state, &cfg, &mut cmds, &mut t, &mut right);
        let start_pos = Vec3::from(right.pose.translation);
        let win_pose = state.window(0).expect("window 0").pose;
        let axis = (Vec3::from(win_pose.translation) - start_pos).normalize();
        push_pose(&mut right, start_pos, axis, push_delta);
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(
            haptic_count(&cmds, Hand::Right, HapticKind::HoverTick),
            0,
            "bound={bound}"
        );
        let scaled = state.window(0).expect("window 0").custom_diagonal_meters;
        assert!(approx(scaled.unwrap(), bound, 1e-5));
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(
            haptic_count(&cmds, Hand::Right, HapticKind::HoverTick),
            0,
            "bound={bound} repeated"
        );
    }
}
