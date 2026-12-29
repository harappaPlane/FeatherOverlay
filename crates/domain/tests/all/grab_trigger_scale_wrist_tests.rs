use crate::grab_scale_test_support::{
    affine_close, approx, haptic_count, has_width_tol, save_count, width_count,
};
use crate::grab_scale_wrist_support::WristScaleRig;
use domain::wrist::{
    satellite_relative_transform, satellite_width_meters, wrist_relative_transform,
};
use domain::{AppCommand, DeviceRole, Hand, HapticKind, InteractionMode, OverlayId};
use glam::{Affine3A, Quat, Vec3};

#[test]
fn wrist_scale_local_space_and_visible_satellites() {
    let mut rig = WristScaleRig::setup(true);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    assert_eq!(save_count(&rig.cmds), 0);
    let start_width = rig.start_width;
    assert!(approx(start_width, 0.12, 1e-6));

    let rigid = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(0.7),
        Vec3::new(0.2, 0.05, -0.15),
    );
    rig.apply_world(rigid);
    assert!(
        approx(rig.state.config.wrist.width_meters, start_width, 1e-6),
        "rigid attached-wrist motion must not scale"
    );
    assert_eq!(width_count(&rig.cmds, OverlayId::Wrist), 0);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        0
    );
    assert_eq!(save_count(&rig.cmds), 0);

    rig.push_local(0.1);
    let expected = start_width * (rig.cfg.input.grab_scale_speed * 0.1).exp();
    assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
    assert!(has_width_tol(&rig.cmds, OverlayId::Wrist, expected, 1e-4));
    assert_eq!(save_count(&rig.cmds), 0);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        0
    );

    let wrist_rel = wrist_relative_transform(&rig.state.config.wrist);
    let mut checked = 0usize;
    for target in [
        OverlayId::WristMedia,
        OverlayId::WristBattery,
        OverlayId::WristToast,
    ] {
        let expected_width = satellite_width_meters(target, expected);
        assert!(
            has_width_tol(&rig.cmds, target, expected_width, 1e-4),
            "missing width for {target:?}"
        );
        let expected_xf = satellite_relative_transform(wrist_rel, target, expected, 1.0);
        let found = rig.cmds.iter().rev().find_map(|c| match *c {
            AppCommand::SetOverlayTransformTrackedDevice {
                target: t,
                role,
                transform,
            } if t == target => Some((role, transform)),
            _ => None,
        });
        let (role, transform) =
            found.unwrap_or_else(|| panic!("missing tracked transform for {target:?}"));
        assert_eq!(role, DeviceRole::LeftController);
        assert!(
            affine_close(transform, expected_xf, 1e-4),
            "transform mismatch for {target:?}"
        );
        checked += 1;
    }
    assert_eq!(checked, 3);
    assert!(!rig.cmds.iter().any(|c| matches!(
        *c,
        AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::Wrist,
            ..
        }
    )));

    for _ in 0..3 {
        rig.tick();
        assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-5));
        for target in [
            OverlayId::Wrist,
            OverlayId::WristMedia,
            OverlayId::WristBattery,
            OverlayId::WristToast,
        ] {
            assert_eq!(width_count(&rig.cmds, target), 0, "target={target:?}");
        }
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
            0
        );
        assert_eq!(save_count(&rig.cmds), 0);
    }
}

#[test]
fn wrist_scale_saves_on_trigger_release_and_grab_end() {
    let mut rig = WristScaleRig::setup(false);
    let start_width = rig.start_width;
    rig.push_local(0.1);
    let expected = start_width * (rig.cfg.input.grab_scale_speed * 0.1).exp();
    assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-4));
    assert_eq!(save_count(&rig.cmds), 0);

    rig.right.trigger_value = 0.0;
    rig.tick();
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            scale: None,
            ..
        }
    ));
    assert_eq!(save_count(&rig.cmds), 1);
    assert!(approx(rig.state.config.wrist.width_meters, expected, 1e-5));

    rig.right.trigger_value = 0.9;
    rig.tick();
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            scale: Some(_),
            ..
        }
    ));
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    rig.push_local(0.2);
    let expected2 = start_width * (rig.cfg.input.grab_scale_speed * 0.2).exp();
    assert!(approx(rig.state.config.wrist.width_meters, expected2, 1e-4));
    assert_eq!(save_count(&rig.cmds), 0);

    rig.right.trigger_value = 0.9;
    rig.right.grab_pressed = false;
    rig.tick();
    assert!(!matches!(rig.state.mode, InteractionMode::Grabbing { .. }));
    assert_eq!(save_count(&rig.cmds), 1);
    assert!(approx(rig.state.config.wrist.width_meters, expected2, 1e-5));
    assert!(rig.state.config.validate().is_ok());
}
