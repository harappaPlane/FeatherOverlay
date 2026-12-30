use domain::wrist::{
    apply_quick_setting, hit_test_wrist, is_wrist_opaque_uv, update_wrist_visibility,
    wrist_buttons_for_view, wrist_world_transform,
};
use domain::{
    AppConfig, Hand, KeyKind, KeyboardLayout, KeyboardLayoutKind, KeyboardSize, ModKey,
    WristButtonAction, WristConfig, WristView,
};
use glam::{Affine3A, Quat, Vec2, Vec3};

fn apply_qs(action: WristButtonAction, cfg: &mut AppConfig) -> bool {
    apply_quick_setting(action, cfg)
}

#[test]
fn keyboard_layouts_bounds_non_overlap_and_extended_scancodes() {
    for kind in [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us] {
        let layout = KeyboardLayout::for_preset(kind, KeyboardSize::FullSize);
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
            ("INS", 0x52_u16, true),
            ("DEL", 0x53, true),
            ("HOME", 0x47, true),
            ("END", 0x4F, true),
            ("PGUP", 0x49, true),
            ("PGDN", 0x51, true),
            ("↑", 0x48, true),
            ("↓", 0x50, true),
            ("←", 0x4B, true),
            ("→", 0x4D, true),
            ("R-Alt", 0x38, true),
            ("R-Ctrl", 0x1D, true),
            ("Ctrl", 0x1D, false),
            ("Alt", 0x38, false),
            ("Shift", 0x2A, false),
            ("Esc", 0x01, false),
        ];
        for (label, scancode, ext) in expected {
            let found = keys
                .iter()
                .find(|k| k.label == label)
                .unwrap_or_else(|| panic!("expected key {label}"));
            assert_eq!(found.scancode, scancode);
            assert_eq!(found.extended, ext);
        }
        let enter = keys
            .iter()
            .find(|k| k.label == "Enter" && !k.extended)
            .expect("expected main Enter key");
        assert_eq!(enter.scancode, 0x1C);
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
    let vis = |shown: bool, wrist_cfg: &WristConfig, deg: f32| {
        update_wrist_visibility(shown, wrist_world, hmd_at(deg), wrist_cfg)
    };

    assert!(vis(false, &cfg.wrist, 0.0));
    assert!(vis(false, &cfg.wrist, 50.0));
    assert!(!vis(false, &cfg.wrist, 51.0));
    assert!(vis(true, &cfg.wrist, 58.0));
    assert!(vis(true, &cfg.wrist, 65.0));
    assert!(!vis(true, &cfg.wrist, 66.0));
    assert!(!vis(true, &cfg.wrist, 90.0));
    assert!(!vis(true, &cfg.wrist, 180.0));

    cfg.wrist.enabled = false;
    assert!(!vis(true, &cfg.wrist, 0.0));
    assert!(!update_wrist_visibility(
        false,
        wrist_world,
        Vec3::NAN,
        &cfg.wrist
    ));

    for view in [WristView::Home, WristView::QuickSettings] {
        for btn in wrist_buttons_for_view(view) {
            assert_eq!(
                hit_test_wrist(Vec2::new(btn.u_min, btn.v_min), view),
                Some(btn.action)
            );
            assert_eq!(
                hit_test_wrist(Vec2::new(btn.u_max, btn.v_max), view),
                Some(btn.action)
            );
        }
        assert_eq!(hit_test_wrist(Vec2::new(0.5, 0.02), view), None);
        assert_eq!(hit_test_wrist(Vec2::new(1.1, 0.5), view), None);
    }
    assert_eq!(hit_test_wrist(Vec2::new(0.5, 0.2), WristView::Home), None);
    let gap = Vec2::new(0.5, 310.0 / 544.0);
    assert!(!is_wrist_opaque_uv(gap, WristView::Home));
    assert_eq!(hit_test_wrist(gap, WristView::Home), None);

    assert!(!cfg.ui.reduce_transparency);
    assert!(apply_qs(
        WristButtonAction::ToggleReduceTransparency,
        &mut cfg
    ));
    assert!(cfg.ui.reduce_transparency);
    assert!(apply_qs(
        WristButtonAction::ToggleReduceTransparency,
        &mut cfg
    ));
    assert!(!cfg.ui.reduce_transparency);

    cfg.display.diagonal_meters = 1.38;
    assert!(apply_qs(WristButtonAction::AdjustDiagonal(1), &mut cfg));
    assert!((cfg.display.diagonal_meters - 1.48).abs() < 1e-5);
    assert!(apply_qs(WristButtonAction::AdjustDiagonal(-1), &mut cfg));
    assert!((cfg.display.diagonal_meters - 1.38).abs() < 1e-5);
    cfg.display.diagonal_meters = 0.25;
    assert!(apply_qs(WristButtonAction::AdjustDiagonal(-1), &mut cfg));
    assert_eq!(cfg.display.diagonal_meters, 0.2);
    assert!(!apply_qs(WristButtonAction::AdjustDiagonal(-1), &mut cfg));
    cfg.display.diagonal_meters = 9.95;
    assert!(apply_qs(WristButtonAction::AdjustDiagonal(1), &mut cfg));
    assert_eq!(cfg.display.diagonal_meters, 10.0);
    assert!(!apply_qs(WristButtonAction::AdjustDiagonal(1), &mut cfg));
    cfg.display.diagonal_meters = f32::NAN;
    assert!(!apply_qs(WristButtonAction::AdjustDiagonal(1), &mut cfg));

    assert!(apply_qs(WristButtonAction::ToggleWristHand, &mut cfg));
    assert_eq!(cfg.wrist.hand, Hand::Right);
    assert!(apply_qs(WristButtonAction::ToggleKeyboardLayout, &mut cfg));
    assert_eq!(cfg.keyboard.layout, KeyboardLayoutKind::Us);
    assert!(apply_qs(WristButtonAction::ToggleKeyboardLayout, &mut cfg));
    assert_eq!(cfg.keyboard.layout, KeyboardLayoutKind::Jis);

    assert_eq!(cfg.keyboard.size, KeyboardSize::Compact);
    assert!(apply_qs(WristButtonAction::CycleKeyboardSize, &mut cfg));
    assert_eq!(cfg.keyboard.size, KeyboardSize::FullSize);
    assert!(apply_qs(WristButtonAction::CycleKeyboardSize, &mut cfg));
    assert_eq!(cfg.keyboard.size, KeyboardSize::Minimum);
    assert!(apply_qs(WristButtonAction::CycleKeyboardSize, &mut cfg));
    assert_eq!(cfg.keyboard.size, KeyboardSize::Compact);

    assert!(!apply_qs(WristButtonAction::CycleTheme, &mut cfg));
    assert!(!apply_qs(WristButtonAction::ToggleBatteryDetail, &mut cfg));

    let rotated = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.5), Vec3::ZERO);
    assert!(wrist_world_transform(rotated, &cfg.wrist).is_finite());
}
