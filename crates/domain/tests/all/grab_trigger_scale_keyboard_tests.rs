use crate::grab_scale_keyboard_support::KeyboardScaleRig;
use crate::grab_scale_test_support::{
    approx, haptic_count, has_width_tol, save_count, width_count,
};
use domain::{Hand, HapticKind, InteractionMode, KeyboardLayout, KeyboardSize, OverlayId};

#[test]
fn keyboard_scale_applies_preset_width_scale_and_saves_on_release() {
    let cases = [
        (KeyboardSize::Minimum, 0.95_f32),
        (KeyboardSize::Compact, 1.00_f32),
        (KeyboardSize::FullSize, 1.24_f32),
    ];
    let mut checked = 0usize;
    for (size, factor) in cases {
        let mut rig = KeyboardScaleRig::setup(size, |cfg| {
            cfg.keyboard.haptics_intensity = 0.0;
            cfg.input.haptics_intensity = 0.6;
        });
        assert_eq!(rig.cfg.keyboard.width_meters, 0.8);
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
            1,
            "size={size:?}"
        );
        assert_eq!(save_count(&rig.cmds), 0);

        rig.push(0.1);
        let expected_base = 0.8 * (rig.cfg.input.grab_scale_speed * 0.1).exp();
        assert!(approx(
            rig.state.config.keyboard.width_meters,
            expected_base,
            1e-4
        ));
        let spec = KeyboardLayout::for_preset(rig.cfg.keyboard.layout, size).spec();
        assert!(approx(spec.width_scale, factor, 1e-6));
        let expected_effective = expected_base * factor;
        assert!(
            has_width_tol(&rig.cmds, OverlayId::Keyboard, expected_effective, 1e-4),
            "size={size:?} expected={expected_effective}"
        );
        assert_eq!(save_count(&rig.cmds), 0);
        assert_eq!(
            haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
            0
        );

        rig.right.trigger_value = 0.0;
        rig.tick();
        assert!(matches!(
            rig.state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Keyboard,
                scale: None,
                ..
            }
        ));
        assert_eq!(save_count(&rig.cmds), 1, "size={size:?}");
        assert!(approx(
            rig.state.config.keyboard.width_meters,
            expected_base,
            1e-4
        ));
        rig.tick();
        assert_eq!(save_count(&rig.cmds), 0);
        checked += 1;
    }
    assert_eq!(checked, cases.len());
}

#[test]
fn keyboard_scale_clamps_bounds_with_one_shot_edge_haptic() {
    let mut rig = KeyboardScaleRig::setup(KeyboardSize::Compact, |_| {});
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::ButtonConfirm),
        1
    );
    rig.push(-5.0);
    assert!(approx(rig.state.config.keyboard.width_meters, 0.2, 1e-5));
    assert!(has_width_tol(&rig.cmds, OverlayId::Keyboard, 0.2, 1e-4));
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
        assert_eq!(width_count(&rig.cmds, OverlayId::Keyboard), 0);
        assert!(approx(rig.state.config.keyboard.width_meters, 0.2, 1e-5));
    }

    rig.push(0.0);
    assert!(approx(rig.state.config.keyboard.width_meters, 0.8, 1e-4));
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        0
    );

    rig.push(-5.0);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        1
    );

    rig.push(0.0);
    rig.push(5.0);
    assert!(approx(rig.state.config.keyboard.width_meters, 3.0, 1e-5));
    assert!(has_width_tol(&rig.cmds, OverlayId::Keyboard, 3.0, 1e-4));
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

    rig.push(0.0);
    rig.push(5.0);
    assert_eq!(
        haptic_count(&rig.cmds, Hand::Right, HapticKind::HoverTick),
        1
    );
    assert_eq!(save_count(&rig.cmds), 0);
    assert!(rig.state.config.validate().is_ok());

    rig.right.grab_pressed = false;
    rig.tick();
    assert!(!matches!(rig.state.mode, InteractionMode::Grabbing { .. }));
    assert_eq!(save_count(&rig.cmds), 1);
}

#[test]
fn keyboard_scale_saves_on_trigger_release_only_when_dirty() {
    let mut rig = KeyboardScaleRig::setup(KeyboardSize::Compact, |_| {});
    rig.right.trigger_value = 0.0;
    rig.tick();
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: None,
            ..
        }
    ));
    assert_eq!(save_count(&rig.cmds), 0);

    rig.right.trigger_value = 0.9;
    rig.tick();
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: Some(_),
            ..
        }
    ));
    rig.right.trigger_value = 0.0;
    rig.tick();
    assert_eq!(save_count(&rig.cmds), 0);

    rig.right.trigger_value = 0.9;
    rig.tick();
    rig.push(0.1);
    let changed = rig.state.config.keyboard.width_meters;
    assert!(changed > 0.8);
    assert_eq!(save_count(&rig.cmds), 0);

    rig.right.trigger_value = 0.0;
    rig.tick();
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: None,
            ..
        }
    ));
    assert_eq!(save_count(&rig.cmds), 1);
    assert!(approx(
        rig.state.config.keyboard.width_meters,
        changed,
        1e-6
    ));
}
