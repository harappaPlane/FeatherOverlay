use crate::grab_scale_keyboard_support::KeyboardScaleRig;
use crate::grab_scale_test_support::{all_widths_finite, approx, haptic_count, save_count};
use domain::{Hand, HapticKind, InteractionMode, KeyboardSize, OverlayId};
use glam::{Affine3A, Mat3, Vec3};

#[test]
fn keyboard_scale_ignores_bad_poses_and_keeps_input_haptics() {
    let mut rig = KeyboardScaleRig::setup(KeyboardSize::Compact, |cfg| {
        cfg.keyboard.haptics_intensity = 0.0;
        cfg.input.haptics_intensity = 0.6;
    });
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    rig.push(0.1);
    let expected = 0.8 * (rig.cfg.input.grab_scale_speed * 0.1).exp();
    assert!(approx(
        rig.state.config.keyboard.width_meters,
        expected,
        1e-4
    ));
    let good_pose = rig.right.pose;
    let bad_poses = [
        Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0)),
        Affine3A::from_translation(Vec3::new(0.0, 0.0, f32::INFINITY)),
        Affine3A::from_mat3_translation(Mat3::ZERO, Vec3::ZERO),
    ];
    for bad in bad_poses {
        rig.right.pose = bad;
        rig.tick();
        assert!(rig.state.config.keyboard.width_meters.is_finite());
        assert!(approx(
            rig.state.config.keyboard.width_meters,
            expected,
            1e-4
        ));
        assert!(all_widths_finite(&rig.cmds));
        assert!(matches!(
            rig.state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Keyboard,
                scale: Some(_),
                ..
            }
        ));
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
            0
        );
        rig.right.pose = good_pose;
        rig.tick();
        assert!(approx(
            rig.state.config.keyboard.width_meters,
            expected,
            1e-4
        ));
    }
    assert_eq!(save_count(&rig.cmds), 0);
}
