use crate::grab_scale_test_support::{
    approx, base_cfg, enter_desktop_scale, haptic_count, has_width, push_pose, save_count,
    setup_desktop_single, start_desktop_grab, tick_right, width_count,
};
use domain::{Hand, HapticKind, OverlayId, math};
use glam::Vec3;

#[test]
fn desktop_scale_clamps_bounds_with_one_shot_edge_haptic() {
    let (cfg, mut state, mut cmds, mut t) = setup_desktop_single(base_cfg());
    let mut right = start_desktop_grab(&mut state, &cfg, &mut cmds, &mut t);
    enter_desktop_scale(&mut state, &cfg, &mut cmds, &mut t, &mut right);
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    let start_diag = cfg.display.diagonal_meters;
    let speed = cfg.input.grab_scale_speed;
    let start_pos = Vec3::from(right.pose.translation);
    let win_pose = state.window(0).unwrap().pose;
    let axis = (Vec3::from(win_pose.translation) - start_pos).normalize();

    push_pose(&mut right, start_pos, axis, -5.0);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        0.2,
        1e-5
    ));
    let min_size = math::size_from_diagonal(0.2, 1920, 1080).unwrap();
    assert!(has_width(&cmds, OverlayId::Desktop(0), min_size.0));
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 1);
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::ButtonConfirm),
        0
    );

    for _ in 0..3 {
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 0);
        assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 0);
        assert!(approx(
            state.window(0).unwrap().custom_diagonal_meters.unwrap(),
            0.2,
            1e-5
        ));
    }
    push_pose(&mut right, start_pos, axis, -6.0);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 0);

    let delta_interior = (0.5_f32 / start_diag).ln() / speed;
    push_pose(&mut right, start_pos, axis, delta_interior);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        0.5,
        1e-3
    ));
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 0);

    push_pose(&mut right, start_pos, axis, 4.0);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        10.0,
        1e-5
    ));
    let max_size = math::size_from_diagonal(10.0, 1920, 1080).unwrap();
    assert!(has_width(&cmds, OverlayId::Desktop(0), max_size.0));
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 1);

    for _ in 0..2 {
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 0);
        assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 0);
    }

    let delta_mid = (5.0_f32 / start_diag).ln() / speed;
    push_pose(&mut right, start_pos, axis, delta_mid);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        5.0,
        1e-3
    ));
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 0);

    push_pose(&mut right, start_pos, axis, 4.0);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        10.0,
        1e-5
    ));
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::HoverTick), 1);
    assert_eq!(save_count(&cmds), 0);
}
