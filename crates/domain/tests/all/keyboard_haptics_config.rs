use domain::{AppConfig, ConfigError, KeyboardConfig};

#[test]
fn keyboard_haptics_intensity_defaults_to_0_60() {
    let kb = KeyboardConfig::default();
    assert!(
        (kb.haptics_intensity - 0.60).abs() < 1e-6,
        "unexpected keyboard haptics default {}",
        kb.haptics_intensity
    );
    let cfg = AppConfig::default();
    assert!((cfg.keyboard.haptics_intensity - 0.60).abs() < 1e-6);
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn keyboard_haptics_intensity_accepts_inclusive_bounds_and_rejects_invalid() {
    for ok in [0.0_f32, 0.60, 1.0] {
        let mut cfg = AppConfig::default();
        cfg.keyboard.haptics_intensity = ok;
        assert_eq!(cfg.validate(), Ok(()), "expected {ok} to validate");
    }
    for bad in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut cfg = AppConfig::default();
        cfg.keyboard.haptics_intensity = bad;
        assert!(
            matches!(cfg.validate(), Err(ConfigError::OutOfRange { .. })),
            "expected {bad} to be OutOfRange"
        );
    }
}
