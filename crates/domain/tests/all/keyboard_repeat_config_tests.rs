use domain::{AppConfig, ConfigError, KeyboardConfig};
use serde::Deserialize;
use serde::de::value::{Error as DeError, MapDeserializer};

fn assert_copy<T: Copy>() {}

fn parse_bool_keyboard_table(entries: Vec<(String, bool)>) -> Result<KeyboardConfig, DeError> {
    let de = MapDeserializer::<_, DeError>::new(entries.into_iter());
    KeyboardConfig::deserialize(de)
}

fn parse_u64_keyboard_table(entries: Vec<(String, u64)>) -> Result<KeyboardConfig, DeError> {
    let de = MapDeserializer::<_, DeError>::new(entries.into_iter());
    KeyboardConfig::deserialize(de)
}

#[test]
fn keyboard_repeat_defaults_keep_app_config_copy_and_valid() {
    assert_copy::<AppConfig>();
    let kb = KeyboardConfig::default();
    assert!(kb.repeat_enabled, "repeat_enabled defaults to true");
    assert_eq!(kb.repeat_delay_ms, 400);
    assert_eq!(kb.repeat_interval_ms, 50);

    let app = AppConfig::default();
    assert!(app.keyboard.repeat_enabled);
    assert_eq!(app.keyboard.repeat_delay_ms, 400);
    assert_eq!(app.keyboard.repeat_interval_ms, 50);
    assert_eq!(app.validate(), Ok(()));
    let copied = app;
    assert_eq!(copied.validate(), Ok(()));
}

#[test]
fn keyboard_repeat_validation_accepts_inclusive_bounds() {
    for delay in [100u64, 400, 2000] {
        let mut cfg = AppConfig::default();
        cfg.keyboard.repeat_delay_ms = delay;
        assert_eq!(cfg.validate(), Ok(()), "delay {delay} must be valid");
    }
    for interval in [20u64, 50, 500] {
        let mut cfg = AppConfig::default();
        cfg.keyboard.repeat_interval_ms = interval;
        assert_eq!(cfg.validate(), Ok(()), "interval {interval} must be valid");
    }
    let mut both_min = AppConfig::default();
    both_min.keyboard.repeat_delay_ms = 100;
    both_min.keyboard.repeat_interval_ms = 20;
    assert_eq!(both_min.validate(), Ok(()));
    let mut both_max = AppConfig::default();
    both_max.keyboard.repeat_delay_ms = 2000;
    both_max.keyboard.repeat_interval_ms = 500;
    assert_eq!(both_max.validate(), Ok(()));
}

#[test]
fn keyboard_repeat_validation_rejects_out_of_range_with_field_names() {
    let mut rejected_delay = 0usize;
    for bad in [0u64, 99, 2001, u64::MAX] {
        let mut cfg = AppConfig::default();
        cfg.keyboard.repeat_delay_ms = bad;
        assert!(
            matches!(
                cfg.validate(),
                Err(ConfigError::OutOfRange { field }) if field == "keyboard.repeat_delay_ms"
            ),
            "delay {bad} must be rejected as keyboard.repeat_delay_ms"
        );
        rejected_delay += 1;
    }
    assert_eq!(rejected_delay, 4);

    let mut rejected_interval = 0usize;
    for bad in [0u64, 19, 501, u64::MAX] {
        let mut cfg = AppConfig::default();
        cfg.keyboard.repeat_interval_ms = bad;
        assert!(
            matches!(
                cfg.validate(),
                Err(ConfigError::OutOfRange { field }) if field == "keyboard.repeat_interval_ms"
            ),
            "interval {bad} must be rejected as keyboard.repeat_interval_ms"
        );
        rejected_interval += 1;
    }
    assert_eq!(rejected_interval, 4);
}

#[test]
fn keyboard_repeat_fields_are_optional_for_legacy_toml_tables() {
    let defaults = KeyboardConfig::default();
    let legacy = parse_bool_keyboard_table(vec![])
        .expect("empty keyboard table must deserialize with serde defaults");
    assert_eq!(legacy.repeat_enabled, defaults.repeat_enabled);
    assert_eq!(legacy.repeat_delay_ms, defaults.repeat_delay_ms);
    assert_eq!(legacy.repeat_interval_ms, defaults.repeat_interval_ms);
    assert_eq!(legacy.haptics_intensity, defaults.haptics_intensity);

    let disabled = parse_bool_keyboard_table(vec![("repeat_enabled".to_string(), false)])
        .expect("partial table with repeat_enabled must parse");
    assert!(!disabled.repeat_enabled);
    assert_eq!(disabled.repeat_delay_ms, 400);
    assert_eq!(disabled.repeat_interval_ms, 50);

    let custom_delay = parse_u64_keyboard_table(vec![("repeat_delay_ms".to_string(), 250)])
        .expect("partial table with repeat_delay_ms must parse");
    assert!(custom_delay.repeat_enabled);
    assert_eq!(custom_delay.repeat_delay_ms, 250);
    assert_eq!(custom_delay.repeat_interval_ms, 50);

    let custom_interval = parse_u64_keyboard_table(vec![("repeat_interval_ms".to_string(), 80)])
        .expect("partial table with repeat_interval_ms must parse");
    assert!(custom_interval.repeat_enabled);
    assert_eq!(custom_interval.repeat_delay_ms, 400);
    assert_eq!(custom_interval.repeat_interval_ms, 80);
}
