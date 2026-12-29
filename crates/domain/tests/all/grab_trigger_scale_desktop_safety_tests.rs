use crate::grab_scale_test_support::{
    all_widths_finite, approx, base_cfg, enter_desktop_scale, haptic_count, push_pose,
    setup_desktop_single, start_desktop_grab, tick_right, width_count,
};
use domain::{Hand, HapticKind, InteractionMode, OverlayId};
use glam::{Affine3A, Mat3, Vec3};

#[test]
fn desktop_scale_rejects_bad_poses_and_sanitizes_speed() {
    let (cfg, mut state, mut cmds, mut t) = setup_desktop_single(base_cfg());
    let mut right = start_desktop_grab(&mut state, &cfg, &mut cmds, &mut t);
    enter_desktop_scale(&mut state, &cfg, &mut cmds, &mut t, &mut right);
    let start_diag = cfg.display.diagonal_meters;
    let start_pos = Vec3::from(right.pose.translation);
    let win_pose = state.window(0).unwrap().pose;
    let axis = (Vec3::from(win_pose.translation) - start_pos).normalize();
    push_pose(&mut right, start_pos, axis, 0.1);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let expected = start_diag * (cfg.input.grab_scale_speed * 0.1).exp();
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        expected,
        1e-4
    ));

    let bad_poses = [
        Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0)),
        Affine3A::from_translation(Vec3::new(0.0, f32::INFINITY, 0.0)),
        Affine3A::from_mat3_translation(Mat3::ZERO, Vec3::ZERO),
    ];
    for bad in bad_poses {
        right.pose = bad;
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        let win = *state.window(0).unwrap();
        assert!(win.custom_diagonal_meters.unwrap().is_finite());
        assert!(approx(win.custom_diagonal_meters.unwrap(), expected, 1e-4));
        assert!(win.size.0.is_finite() && win.size.0 > 0.0);
        assert!(all_widths_finite(&cmds));
        assert!(matches!(
            state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Desktop(0),
                scale: Some(_),
                ..
            }
        ));
        push_pose(&mut right, start_pos, axis, 0.1);
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert!(approx(
            state.window(0).unwrap().custom_diagonal_meters.unwrap(),
            expected,
            1e-4
        ));
    }

    let (cfg2, mut state2, mut cmds2, mut t2) = setup_desktop_single(base_cfg());
    let mut r2 = start_desktop_grab(&mut state2, &cfg2, &mut cmds2, &mut t2);
    let good_pose = r2.pose;
    r2.pose = Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    r2.trigger_value = 0.9;
    tick_right(&mut state2, &cfg2, &mut cmds2, &mut t2, r2);
    assert!(matches!(
        state2.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: None,
            ..
        }
    ));
    assert_eq!(
        haptic_count(&cmds2, Hand::Right, HapticKind::ButtonConfirm),
        0
    );
    assert_eq!(width_count(&cmds2, OverlayId::Desktop(0)), 0);
    assert!(state2.window(0).unwrap().custom_diagonal_meters.is_none());
    r2.pose = good_pose;
    tick_right(&mut state2, &cfg2, &mut cmds2, &mut t2, r2);
    assert!(matches!(
        state2.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: Some(_),
            ..
        }
    ));
    assert_eq!(
        haptic_count(&cmds2, Hand::Right, HapticKind::ButtonConfirm),
        1
    );

    for (speed, effective) in [
        (f32::NAN, 2.0_f32),
        (f32::INFINITY, 2.0_f32),
        (9.0, 5.0),
        (-1.0, 0.5),
    ] {
        let mut bad_cfg = base_cfg();
        bad_cfg.input.grab_scale_speed = speed;
        let (bad_cfg, mut s, mut c, mut tt) = setup_desktop_single(bad_cfg);
        let mut rr = start_desktop_grab(&mut s, &bad_cfg, &mut c, &mut tt);
        enter_desktop_scale(&mut s, &bad_cfg, &mut c, &mut tt, &mut rr);
        let pos = Vec3::from(rr.pose.translation);
        let wp = s.window(0).unwrap().pose;
        let ax = (Vec3::from(wp.translation) - pos).normalize();
        push_pose(&mut rr, pos, ax, 0.1);
        tick_right(&mut s, &bad_cfg, &mut c, &mut tt, rr);
        let actual = s.window(0).unwrap().custom_diagonal_meters.unwrap();
        let expect = bad_cfg.display.diagonal_meters * (effective * 0.1).exp();
        assert!(
            actual.is_finite() && approx(actual, expect, 1e-3),
            "speed={speed} actual={actual} expect={expect}"
        );
        assert!(all_widths_finite(&c));
    }
}
