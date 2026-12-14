use domain::wrist::{
    apply_quick_setting, hit_test_wrist_button, update_wrist_visibility, wrist_buttons,
    wrist_world_transform,
};
use domain::{
    AppConfig, Hand, KeyKind, KeyboardLayout, KeyboardLayoutKind, ModKey, WristButtonAction,
};
use glam::{Affine3A, Quat, Vec2, Vec3};

#[test]
fn keyboard_layouts_bounds_non_overlap_and_extended_scancodes() {
    for kind in [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us] {
        let layout = KeyboardLayout::for_kind(kind);
        let keys = layout.keys();
        assert!(!keys.is_empty());

        for (i, a) in keys.iter().enumerate() {
            assert_eq!(a.id as usize, i);
            assert!(0.0 <= a.u_min && a.u_min < a.u_max && a.u_max <= 1.0);
            assert!(0.0 <= a.v_min && a.v_min < a.v_max && a.v_max <= 1.0);
            assert_eq!(layout.key_by_id(a.id), Some(a));

            let center = Vec2::new((a.u_min + a.u_max) * 0.5, (a.v_min + a.v_max) * 0.5);
            assert_eq!(layout.hit_test(center).map(|(id, _)| id), Some(a.id));

            for b in keys.iter().skip(i + 1) {
                let overlap = a.u_min < b.u_max
                    && a.u_max > b.u_min
                    && a.v_min < b.v_max
                    && a.v_max > b.v_min;
                assert!(!overlap, "keys {} and {} overlap", a.label, b.label);
            }
        }

        assert!(layout.hit_test(Vec2::new(-0.01, 0.5)).is_none());
        assert!(layout.hit_test(Vec2::new(1.01, 0.5)).is_none());
        assert!(layout.hit_test(Vec2::new(0.5, f32::NAN)).is_none());

        let expected = [
            ("Ins", 0x52_u16, true),
            ("Del", 0x53, true),
            ("Home", 0x47, true),
            ("End", 0x4F, true),
            ("PgUp", 0x49, true),
            ("PgDn", 0x51, true),
            ("↑", 0x48, true),
            ("↓", 0x50, true),
            ("←", 0x4B, true),
            ("→", 0x4D, true),
            ("R-Alt", 0x38, true),
            ("R-Ctrl", 0x1D, true),
            ("Ctrl", 0x1D, false),
            ("Alt", 0x38, false),
            ("Shift", 0x2A, false),
            ("Enter", 0x1C, false),
            ("Esc", 0x01, false),
        ];
        for (label, scancode, ext) in expected {
            let found = keys
                .iter()
                .find(|k| k.label == label)
                .expect("expected key");
            assert_eq!(found.scancode, scancode);
            assert_eq!(found.extended, ext);
        }
        assert!(
            keys.iter()
                .any(|k| k.kind == KeyKind::ImeToggle && k.scancode == 0x29 && !k.extended)
        );
        assert!(
            keys.iter()
                .any(|k| k.kind == KeyKind::Modifier(ModKey::Shift))
        );
    }
}

#[test]
fn wrist_gaze_hysteresis_hit_tests_and_quick_settings() {
    let mut cfg = AppConfig::default();
    cfg.wrist.offset_x = 0.0;
    cfg.wrist.offset_y = 0.0;
    cfg.wrist.offset_z = 0.0;
    cfg.wrist.rotation_x_deg = 0.0;
    let wrist_world = wrist_world_transform(Affine3A::IDENTITY, &cfg.wrist);

    let hmd_at = |deg: f32| {
        let r = deg.to_radians();
        Vec3::new(r.sin(), 0.0, r.cos())
    };

    assert!(update_wrist_visibility(
        false,
        wrist_world,
        hmd_at(0.0),
        &cfg.wrist
    ));
    assert!(update_wrist_visibility(
        false,
        wrist_world,
        hmd_at(50.0),
        &cfg.wrist
    ));
    assert!(!update_wrist_visibility(
        false,
        wrist_world,
        hmd_at(51.0),
        &cfg.wrist
    ));
    assert!(update_wrist_visibility(
        true,
        wrist_world,
        hmd_at(58.0),
        &cfg.wrist
    ));
    assert!(update_wrist_visibility(
        true,
        wrist_world,
        hmd_at(65.0),
        &cfg.wrist
    ));
    assert!(!update_wrist_visibility(
        true,
        wrist_world,
        hmd_at(66.0),
        &cfg.wrist
    ));
    assert!(!update_wrist_visibility(
        true,
        wrist_world,
        hmd_at(90.0),
        &cfg.wrist
    ));
    assert!(!update_wrist_visibility(
        true,
        wrist_world,
        hmd_at(180.0),
        &cfg.wrist
    ));

    cfg.wrist.enabled = false;
    assert!(!update_wrist_visibility(
        true,
        wrist_world,
        hmd_at(0.0),
        &cfg.wrist
    ));
    assert!(!update_wrist_visibility(
        false,
        wrist_world,
        Vec3::NAN,
        &cfg.wrist
    ));

    for open in [false, true] {
        for btn in wrist_buttons(open) {
            assert_eq!(
                hit_test_wrist_button(Vec2::new(btn.u_min, btn.v_min), open),
                Some(btn.action)
            );
            assert_eq!(
                hit_test_wrist_button(Vec2::new(btn.u_max, btn.v_max), open),
                Some(btn.action)
            );
        }
        assert_eq!(hit_test_wrist_button(Vec2::new(0.01, 0.5), open), None);
        assert_eq!(hit_test_wrist_button(Vec2::new(1.1, 0.5), open), None);
    }
    assert_eq!(hit_test_wrist_button(Vec2::new(0.5, 0.2), false), None);

    assert!(apply_quick_setting(
        WristButtonAction::CycleCaptureFps,
        &mut cfg
    ));
    assert_eq!(cfg.performance.capture_fps, 60);
    assert!(apply_quick_setting(
        WristButtonAction::CycleCaptureFps,
        &mut cfg
    ));
    assert_eq!(cfg.performance.capture_fps, 90);
    assert!(apply_quick_setting(
        WristButtonAction::CycleCaptureFps,
        &mut cfg
    ));
    assert_eq!(cfg.performance.capture_fps, 30);

    cfg.display.opacity = 0.1;
    assert!(!apply_quick_setting(
        WristButtonAction::AdjustOpacity(-1),
        &mut cfg
    ));
    assert!(apply_quick_setting(
        WristButtonAction::AdjustOpacity(1),
        &mut cfg
    ));
    assert!(apply_quick_setting(
        WristButtonAction::ToggleWristHand,
        &mut cfg
    ));
    assert_eq!(cfg.wrist.hand, Hand::Right);
    assert!(apply_quick_setting(
        WristButtonAction::ToggleKeyboardLayout,
        &mut cfg
    ));
    assert_eq!(cfg.keyboard.layout, KeyboardLayoutKind::Us);

    let rotated = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.5), Vec3::ZERO);
    assert!(wrist_world_transform(rotated, &cfg.wrist).is_finite());
}
