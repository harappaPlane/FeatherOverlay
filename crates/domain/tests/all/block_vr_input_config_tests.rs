use domain::{AppConfig, InputConfig};
use serde::Deserialize;
use serde::de::value::{Error as DeError, MapDeserializer};

fn parse_input_bool_table(entries: Vec<(String, bool)>) -> Result<InputConfig, DeError> {
    let de = MapDeserializer::<_, DeError>::new(entries.into_iter());
    InputConfig::deserialize(de)
}

fn entry(key: &str, value: bool) -> (String, bool) {
    (key.to_string(), value)
}

#[test]
fn block_vr_input_defaults_false_and_keeps_config_valid() {
    let input = InputConfig::default();
    assert!(!input.block_vr_input);

    let mut app = AppConfig::default();
    assert!(!app.input.block_vr_input);
    assert_eq!(app.validate(), Ok(()));

    app.input.block_vr_input = true;
    assert_eq!(app.validate(), Ok(()));
}

#[test]
fn missing_block_vr_input_in_partial_table_falls_back_to_false() {
    let empty = parse_input_bool_table(vec![]).expect("empty table must use serde defaults");
    assert_eq!(empty, InputConfig::default());
    assert!(!empty.block_vr_input);

    // Existing TOML `[input]` tables may set sibling keys while omitting the new key.
    let partial = parse_input_bool_table(vec![entry("haptics_enabled", false)])
        .expect("partial table must deserialize with defaults");
    assert!(!partial.block_vr_input);
    assert!(!partial.haptics_enabled);
    assert_eq!(
        partial.trigger_press_threshold,
        InputConfig::default().trigger_press_threshold
    );
    assert_eq!(
        partial.scroll_sensitivity,
        InputConfig::default().scroll_sensitivity
    );
}

#[test]
fn explicit_block_vr_input_values_parse_from_table() {
    let on = parse_input_bool_table(vec![entry("block_vr_input", true)])
        .expect("block_vr_input = true must parse");
    assert!(on.block_vr_input);

    let off = parse_input_bool_table(vec![
        entry("haptics_enabled", false),
        entry("block_vr_input", false),
    ])
    .expect("partial table with block_vr_input = false must parse");
    assert!(!off.block_vr_input);
    assert!(!off.haptics_enabled);
    assert_eq!(
        off.grab_depth_speed,
        InputConfig::default().grab_depth_speed
    );
}
