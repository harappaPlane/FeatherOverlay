use domain::wrist::{WRIST_ASPECT_RATIO, hit_test_wrist, is_wrist_opaque_uv};
use domain::{
    DOCK_BUTTONS, HOME_BUTTONS, WRIST_HOME_BATTERY_HIT_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH,
    WristButtonAction, button_px_rect,
};
use glam::Vec2;

fn uv_at_y(y: f32) -> Vec2 {
    Vec2::new(0.5, y / WRIST_TEX_HEIGHT as f32)
}

#[test]
fn wrist_texture_dimensions_and_home_battery_rect_match_contract() {
    assert_eq!(WRIST_TEX_WIDTH, 512);
    assert_eq!(WRIST_TEX_HEIGHT, 424);
    assert!((WRIST_ASPECT_RATIO - 512.0 / 424.0).abs() < 1e-6);
    assert_eq!(WRIST_HOME_BATTERY_HIT_RECT, (392, 232, 104, 56));
    assert_eq!(DOCK_BUTTONS.len(), 6);
    assert_eq!(HOME_BUTTONS.len(), 7);

    let gear = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleSettings)
        .expect("settings gear");
    assert_eq!(button_px_rect(gear), (425, 332, 72, 80));

    let battery = HOME_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleBatteryDetail)
        .expect("battery hit target");
    assert_eq!(button_px_rect(battery), WRIST_HOME_BATTERY_HIT_RECT);

    let mut actions = [WristButtonAction::AddWindow; 6];
    for (slot, def) in DOCK_BUTTONS.iter().enumerate() {
        actions[slot] = def.action;
    }
    for required in [
        WristButtonAction::AddWindow,
        WristButtonAction::ToggleDesktop,
        WristButtonAction::ToggleKeyboard,
        WristButtonAction::ResetPose,
        WristButtonAction::ToggleMediaPlayer,
        WristButtonAction::ToggleSettings,
    ] {
        assert!(actions.contains(&required), "missing dock {required:?}");
    }
    for def in HOME_BUTTONS {
        let (x, y, w, h) = button_px_rect(def);
        assert!(x + w <= WRIST_TEX_WIDTH && y + h <= WRIST_TEX_HEIGHT);
        assert!((def.u_min - x as f32 / WRIST_TEX_WIDTH as f32).abs() < 1e-6);
        assert!((def.v_min - y as f32 / WRIST_TEX_HEIGHT as f32).abs() < 1e-6);
        assert!((def.u_max - (x + w) as f32 / WRIST_TEX_WIDTH as f32).abs() < 1e-6);
        assert!((def.v_max - (y + h) as f32 / WRIST_TEX_HEIGHT as f32).abs() < 1e-6);
    }
}

#[test]
fn opaque_uv_rejects_gap_and_non_finite_or_out_of_range_values() {
    for y in [300.01_f32, 305.0, 310.0, 319.99] {
        let uv = uv_at_y(y);
        assert!(!is_wrist_opaque_uv(uv), "gap y={y}");
        assert_eq!(hit_test_wrist(uv), None, "gap y={y}");
    }
    assert!(is_wrist_opaque_uv(uv_at_y(299.0)));
    assert!(is_wrist_opaque_uv(uv_at_y(320.0)));
    assert!(is_wrist_opaque_uv(uv_at_y(424.0)));
    for bad in [
        Vec2::NAN,
        Vec2::INFINITY,
        Vec2::NEG_INFINITY,
        Vec2::new(-0.01, 0.5),
        Vec2::new(1.01, 0.5),
        Vec2::new(0.5, -0.01),
        Vec2::new(0.5, 1.01),
    ] {
        assert!(!is_wrist_opaque_uv(bad), "uv={bad:?}");
        assert_eq!(hit_test_wrist(bad), None, "uv={bad:?}");
    }
}

#[test]
fn hit_test_wrist_hits_settings_gear_and_bottom_right_battery() {
    let gear = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleSettings)
        .expect("settings gear");
    let gear_uv = Vec2::new(
        (gear.u_min + gear.u_max) * 0.5,
        (gear.v_min + gear.v_max) * 0.5,
    );
    assert_eq!(
        hit_test_wrist(gear_uv),
        Some(WristButtonAction::ToggleSettings)
    );

    let battery_uv = Vec2::new(
        (392.0 + 104.0 * 0.5) / WRIST_TEX_WIDTH as f32,
        (232.0 + 56.0 * 0.5) / WRIST_TEX_HEIGHT as f32,
    );
    assert_eq!(
        hit_test_wrist(battery_uv),
        Some(WristButtonAction::ToggleBatteryDetail)
    );
    assert_eq!(hit_test_wrist(uv_at_y(200.0)), None);
    assert_eq!(hit_test_wrist(uv_at_y(430.0)), None);
}
