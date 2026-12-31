use domain::AppConfig;
use domain::settings::{SettingId, is_setting_disabled, monitor_grid_metrics};

#[test]
fn setting_disabled_rules_cover_reduce_transparency_and_keyboard_repeat() {
    let mut cfg = AppConfig::default();
    assert!(!is_setting_disabled(SettingId::UiPanelOpacity, &cfg));
    cfg.ui.reduce_transparency = true;
    assert!(is_setting_disabled(SettingId::UiPanelOpacity, &cfg));
    assert!(!is_setting_disabled(SettingId::UiBorderStrength, &cfg));
    assert!(!is_setting_disabled(SettingId::KeyboardRepeatDelayMs, &cfg));

    cfg.keyboard.repeat_enabled = false;
    assert!(is_setting_disabled(SettingId::KeyboardRepeatDelayMs, &cfg));
    assert!(is_setting_disabled(
        SettingId::KeyboardRepeatIntervalMs,
        &cfg
    ));
    assert!(!is_setting_disabled(SettingId::KeyboardWidthMeters, &cfg));
}

#[test]
fn monitor_grid_metrics_are_three_by_one_then_four_by_two() {
    for n in 1..=3 {
        assert_eq!(monitor_grid_metrics(n), (3, 1), "monitors={n}");
    }
    for n in 4..=8 {
        assert_eq!(monitor_grid_metrics(n), (4, 2), "monitors={n}");
    }
}
