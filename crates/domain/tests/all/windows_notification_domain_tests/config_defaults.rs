use domain::{AppConfig, ConfigError};

#[test]
fn notification_config_defaults_enable_haptics_at_documented_intensity() {
    let cfg = AppConfig::default();
    assert!(cfg.notifications.enabled);
    assert!((cfg.notifications.haptics_intensity - 0.40).abs() < 1e-6);
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn notification_haptics_intensity_accepts_inclusive_bounds() {
    for intensity in [0.0_f32, 0.4, 1.0] {
        let mut cfg = AppConfig::default();
        cfg.notifications.haptics_intensity = intensity;
        assert_eq!(cfg.validate(), Ok(()), "intensity={intensity}");
    }
}

#[test]
fn notification_haptics_intensity_rejects_out_of_range_and_non_finite() {
    for bad in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut cfg = AppConfig::default();
        cfg.notifications.haptics_intensity = bad;
        assert_eq!(
            cfg.validate(),
            Err(ConfigError::OutOfRange {
                field: "notifications.haptics_intensity",
            }),
            "intensity={bad}"
        );
    }
}
