#[path = "common/json.rs"]
mod json;

use std::fs;
use std::path::PathBuf;

use json::{JsonValue, parse_json};

fn load_asset_json(name: &str) -> (String, JsonValue) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets")
        .join(name);
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    let parsed = parse_json(&raw).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    (raw, parsed)
}

#[test]
fn bindings_never_mix_click_with_held_or_double_and_vive_grip_is_clean() {
    let binding_files = [
        ("knuckles", "bindings_knuckles.json"),
        ("oculus_touch", "bindings_oculus_touch.json"),
        ("vive_controller", "bindings_vive_controller.json"),
    ];

    for (ctrl, file) in binding_files {
        let (raw, doc) = load_asset_json(file);
        assert!(
            !raw.contains("/input/system"),
            "{file} must never bind /input/system"
        );

        let bindings = doc.get("bindings").and_then(JsonValue::as_object).unwrap();
        let mut saw_toggle_overlay = false;
        let mut saw_vive_grip = false;

        for set_val in bindings.values() {
            let Some(sources) = set_val.get("sources").and_then(JsonValue::as_array) else {
                continue;
            };
            for src in sources {
                let path = src.get("path").and_then(JsonValue::as_str).unwrap();
                let inputs = src.get("inputs").and_then(JsonValue::as_object).unwrap();

                let has_held_or_double =
                    inputs.contains_key("held") || inputs.contains_key("double");
                if has_held_or_double {
                    assert!(
                        !inputs.contains_key("click"),
                        "{file} ({path}) must use \"single\" instead of \"click\" when coexisting with held/double"
                    );
                }

                for (input_kind, spec) in inputs {
                    let out = spec.get("output").and_then(JsonValue::as_str).unwrap();
                    if out == "/actions/global/in/toggle_overlay" {
                        saw_toggle_overlay = true;
                        assert_eq!(
                            input_kind, "double",
                            "{file} ({path}) toggle_overlay must use \"double\", got \"{input_kind}\""
                        );
                    }
                }

                if ctrl == "vive_controller" && path.ends_with("/input/grip") {
                    saw_vive_grip = true;
                    assert!(
                        !inputs.contains_key("double"),
                        "{file} ({path}) must not coexist with \"double\" on grip"
                    );
                    assert_eq!(
                        inputs.len(),
                        1,
                        "{file} ({path}) grip should bind grab only"
                    );
                    assert_eq!(
                        inputs
                            .get("click")
                            .and_then(|v| v.get("output"))
                            .and_then(JsonValue::as_str),
                        Some("/actions/overlay_active/in/grab")
                    );
                }
            }
        }

        assert!(saw_toggle_overlay, "{file} must bind toggle_overlay");
        if ctrl == "vive_controller" {
            assert!(saw_vive_grip, "{file} must bind grip");
        }
    }
}
