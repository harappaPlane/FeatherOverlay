use domain::settings::{
    SettingId, SettingsCategory, UI_TRIGGER_PRESS_MAX, UI_TRIGGER_RELEASE_MAX,
    apply_setting_slider, reset_category, set_grab_max_distance, set_grab_min_distance,
    set_trigger_press, set_trigger_release, set_wrist_hide_angle, set_wrist_show_angle,
};
use domain::{AppConfig, Language, WristConfig};

fn assert_trigger_invariant(cfg: &AppConfig) {
    assert!(cfg.validate().is_ok(), "config must stay valid: {cfg:?}");
    let i = &cfg.input;
    assert!(i.trigger_press_threshold.is_finite());
    assert!(i.trigger_release_threshold.is_finite());
    assert!((0.50..=UI_TRIGGER_PRESS_MAX).contains(&i.trigger_press_threshold));
    assert!((0.10..=UI_TRIGGER_RELEASE_MAX).contains(&i.trigger_release_threshold));
    assert!(i.trigger_release_threshold <= i.trigger_press_threshold - 0.05 + 1e-5);
}

fn assert_grab_invariant(cfg: &AppConfig) {
    assert!(cfg.validate().is_ok(), "config must stay valid: {cfg:?}");
    let i = &cfg.input;
    assert!(i.grab_min_distance.is_finite() && i.grab_max_distance.is_finite());
    assert!((0.20..=1.00).contains(&i.grab_min_distance));
    assert!((1.00..=10.00).contains(&i.grab_max_distance));
    assert!(i.grab_min_distance < i.grab_max_distance);
}

fn assert_wrist_angle_invariant(cfg: &AppConfig) {
    assert!(cfg.validate().is_ok(), "config must stay valid: {cfg:?}");
    let w = &cfg.wrist;
    assert!(w.show_angle_deg.is_finite() && w.hide_angle_deg.is_finite());
    assert!((20.0..=80.0).contains(&w.show_angle_deg));
    assert!((25.0..=90.0).contains(&w.hide_angle_deg));
    assert!(w.hide_angle_deg + 1e-5 >= w.show_angle_deg + 5.0);
}

#[test]
fn trigger_threshold_clamps_preserve_mutual_invariant() {
    let mut cfg = AppConfig::default();
    set_trigger_press(&mut cfg, 0.50);
    assert!((cfg.input.trigger_press_threshold - 0.50).abs() < 1e-6);
    assert!(cfg.input.trigger_release_threshold <= 0.45 + 1e-5);
    assert_trigger_invariant(&cfg);

    let mut cfg = AppConfig::default();
    set_trigger_release(&mut cfg, 0.85);
    assert!((cfg.input.trigger_release_threshold - 0.85).abs() < 1e-6);
    assert!((cfg.input.trigger_press_threshold - 0.90).abs() < 1e-6);
    assert_trigger_invariant(&cfg);

    for v in [
        -1.0,
        0.0,
        0.5,
        0.99,
        2.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut press_cfg = AppConfig::default();
        set_trigger_press(&mut press_cfg, v);
        assert_trigger_invariant(&press_cfg);
        let mut release_cfg = AppConfig::default();
        set_trigger_release(&mut release_cfg, v);
        assert_trigger_invariant(&release_cfg);
    }
}

#[test]
fn trigger_release_slider_right_edge_caps_press_at_0_90_and_preserves_high_config_values() {
    let mut cfg = AppConfig::default();
    let flags = apply_setting_slider(SettingId::InputTriggerRelease, 1.0, &mut cfg);
    assert!(flags.changed);
    assert!(cfg.input.trigger_press_threshold <= 0.90 + 1e-5);
    assert!(cfg.input.trigger_release_threshold <= 0.85 + 1e-5);
    assert!(cfg.input.trigger_release_threshold <= cfg.input.trigger_press_threshold - 0.05 + 1e-5);
    assert_trigger_invariant(&cfg);

    let mut high = AppConfig::default();
    high.input.trigger_press_threshold = 0.95;
    high.input.trigger_release_threshold = 0.60;
    assert!(high.validate().is_ok());
    let flags = apply_setting_slider(SettingId::UiBorderStrength, 0.75, &mut high);
    assert!(flags.changed);
    assert!((high.input.trigger_press_threshold - 0.95).abs() < 1e-6);
    assert!((high.input.trigger_release_threshold - 0.60).abs() < 1e-6);
}

#[test]
fn grab_distance_clamps_preserve_strict_order() {
    let mut cfg = AppConfig::default();
    cfg.input.grab_max_distance = 1.0;
    set_grab_min_distance(&mut cfg, 1.0);
    assert!((cfg.input.grab_min_distance - 1.0).abs() < 1e-6);
    assert!((cfg.input.grab_max_distance - 1.10).abs() < 1e-5);
    assert_grab_invariant(&cfg);

    let mut cfg = AppConfig::default();
    set_grab_max_distance(&mut cfg, 1.0);
    assert!((cfg.input.grab_max_distance - 1.0).abs() < 1e-6);
    assert_grab_invariant(&cfg);

    let mut cfg = AppConfig::default();
    cfg.input.grab_min_distance = 0.95;
    cfg.input.grab_max_distance = 1.0;
    set_grab_min_distance(&mut cfg, 1.0);
    set_grab_max_distance(&mut cfg, 1.0);
    assert!((cfg.input.grab_min_distance - 0.90).abs() < 1e-5);
    assert_grab_invariant(&cfg);

    for v in [
        -5.0,
        0.0,
        0.2,
        1.0,
        10.0,
        20.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut min_cfg = AppConfig::default();
        set_grab_min_distance(&mut min_cfg, v);
        assert_grab_invariant(&min_cfg);
        let mut max_cfg = AppConfig::default();
        set_grab_max_distance(&mut max_cfg, v);
        assert_grab_invariant(&max_cfg);
    }
}

#[test]
fn wrist_angle_clamps_preserve_hysteresis_gap() {
    let mut cfg = AppConfig::default();
    set_wrist_show_angle(&mut cfg, 80.0);
    assert!((cfg.wrist.show_angle_deg - 80.0).abs() < 1e-6);
    assert!((cfg.wrist.hide_angle_deg - 85.0).abs() < 1e-6);
    assert_wrist_angle_invariant(&cfg);

    let mut cfg = AppConfig::default();
    set_wrist_hide_angle(&mut cfg, 25.0);
    assert!((cfg.wrist.hide_angle_deg - 25.0).abs() < 1e-6);
    assert!((cfg.wrist.show_angle_deg - 20.0).abs() < 1e-6);
    assert_wrist_angle_invariant(&cfg);

    for v in [
        -10.0,
        20.0,
        80.0,
        90.0,
        100.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut show_cfg = AppConfig::default();
        set_wrist_show_angle(&mut show_cfg, v);
        assert_wrist_angle_invariant(&show_cfg);
        let mut hide_cfg = AppConfig::default();
        set_wrist_hide_angle(&mut hide_cfg, v);
        assert_wrist_angle_invariant(&hide_cfg);
    }
}

#[test]
fn reset_category_wrist_restores_hidden_offsets_rotations_and_defaults() {
    let mut cfg = AppConfig::default();
    cfg.display.diagonal_meters = 2.5;
    cfg.ui.language = Language::En;
    cfg.wrist.offset_x = 0.55;
    cfg.wrist.offset_y = -0.40;
    cfg.wrist.offset_z = 0.90;
    cfg.wrist.rotation_x_deg = 77.0;
    cfg.wrist.rotation_y_deg = -33.0;
    cfg.wrist.rotation_z_deg = 120.0;
    cfg.wrist.show_angle_deg = 30.0;
    cfg.wrist.hide_angle_deg = 60.0;
    cfg.wrist.width_meters = 0.30;
    assert!(cfg.validate().is_ok());

    let flags = reset_category(SettingsCategory::Wrist, &mut cfg);
    assert!(flags.changed);
    assert_eq!(cfg.wrist, WristConfig::default());
    assert_eq!(cfg.wrist.offset_x, 0.0);
    assert_eq!(cfg.wrist.rotation_x_deg, -80.0);
    assert_eq!(cfg.display.diagonal_meters, 2.5);
    assert_eq!(cfg.ui.language, Language::En);
    assert!(cfg.validate().is_ok());
}
