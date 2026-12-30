use crate::grab_scale_test_support::{
    all_widths_finite, approx, haptic_count, has_width_tol, save_count, width_count,
};
use crate::grab_scale_wrist_support::WristScaleRig;
use domain::{Hand, HapticKind, InteractionMode, OverlayId};
use glam::{Affine3A, Mat3, Vec3};

#[test]
fn wrist_scale_clamps_bounds_with_one_shot_edge_haptic() {
    let mut rig = WristScaleRig::setup(false);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    assert!(approx(rig.start_width, 0.12, 1e-6));

    rig.push_local(-5.0);
    assert!(approx(rig.state.config.wrist.width_meters, 0.05, 1e-5));
    assert!(has_width_tol(&rig.cmds, OverlayId::Wrist, 0.05, 1e-4));
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        1
    );
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        0
    );
    for _ in 0..2 {
        rig.tick();
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
            0
        );
        assert_eq!(width_count(&rig.cmds, OverlayId::Wrist), 0);
        assert!(approx(rig.state.config.wrist.width_meters, 0.05, 1e-5));
    }

    rig.push_local(0.0);
    assert!(approx(rig.state.config.wrist.width_meters, 0.12, 1e-4));
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        0
    );

    rig.push_local(-5.0);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        1
    );

    rig.push_local(0.0);
    rig.push_local(5.0);
    assert!(approx(rig.state.config.wrist.width_meters, 0.40, 1e-5));
    assert!(has_width_tol(&rig.cmds, OverlayId::Wrist, 0.40, 1e-4));
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        1
    );
    for _ in 0..2 {
        rig.tick();
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
            0
        );
    }

    rig.push_local(0.0);
    rig.push_local(5.0);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        1
    );
    assert_eq!(save_count(&rig.cmds), 0);
}

#[test]
fn wrist_scale_survives_bad_ctrl_and_anchor_poses() {
    let mut rig = WristScaleRig::setup(false);
    let start_width = rig.start_width;
    rig.push_local(0.1);
    let expected = start_width * (rig.cfg.input.grab_scale_speed * 0.1).exp();
    assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
    let bad_poses = [
        Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0)),
        Affine3A::from_translation(Vec3::new(0.0, f32::INFINITY, 0.0)),
        Affine3A::from_mat3_translation(Mat3::ZERO, Vec3::ZERO),
    ];

    let good_right = rig.right;
    for bad in bad_poses {
        rig.right.pose = bad;
        rig.tick();
        assert!(rig.state.config.wrist.width_meters.is_finite());
        assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
        assert!(all_widths_finite(&rig.cmds));
        assert!(matches!(
            rig.state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Wrist,
                scale: Some(_),
                ..
            }
        ));
        rig.right = good_right;
        rig.push_local(0.1);
        assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
    }

    let good_left = rig.left;
    for bad in bad_poses {
        rig.left.pose = bad;
        rig.right = good_right;
        rig.tick();
        assert!(rig.state.config.wrist.width_meters.is_finite());
        assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
        assert!(all_widths_finite(&rig.cmds));
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
            0
        );
        rig.left = good_left;
        rig.right = good_right;
        rig.push_local(0.1);
        assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
    }
    assert!(rig.state.config.validate().is_ok());
    assert_eq!(save_count(&rig.cmds), 0);
}
