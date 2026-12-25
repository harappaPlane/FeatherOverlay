#[path = "common/json.rs"]
mod json;
use json::{JsonValue, parse_json};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn load_asset_json(name: &str) -> (String, JsonValue) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets")
        .join(name);
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    let parsed = parse_json(&raw).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    (raw, parsed)
}

fn str_field<'a>(v: &'a JsonValue, key: &str) -> &'a str {
    v.get(key).and_then(JsonValue::as_str).unwrap()
}

#[test]
fn controller_bindings_cover_all_actions_and_never_bind_system_button() {
    let (_raw, actions_doc) = load_asset_json("actions.json");
    let defined_actions: BTreeSet<String> = actions_doc
        .get("actions")
        .and_then(JsonValue::as_array)
        .unwrap()
        .iter()
        .map(|a| str_field(a, "name").to_string())
        .collect();
    let default_bindings = actions_doc
        .get("default_bindings")
        .and_then(JsonValue::as_array)
        .unwrap();
    for entry in default_bindings {
        let expected_ctrl = str_field(entry, "controller_type");
        let file = str_field(entry, "binding_url");
        let (raw, doc) = load_asset_json(file);
        assert_eq!(
            doc.get("category").and_then(JsonValue::as_str),
            Some("steamvr_input")
        );
        assert_eq!(
            doc.get("controller_type").and_then(JsonValue::as_str),
            Some(expected_ctrl)
        );
        // SteamVR-reserved System Menu button must never be bound.
        assert!(!raw.contains("/input/system"), "{file} binds /input/system");
        let bindings_obj = doc.get("bindings").and_then(JsonValue::as_object).unwrap();
        let mut bound_actions = BTreeSet::new();
        for (set_name, set_val) in bindings_obj {
            if let Some(poses) = set_val.get("poses").and_then(JsonValue::as_array) {
                for pose in poses {
                    let path = str_field(pose, "path");
                    assert!(!path.contains("/input/system"));
                    let out = str_field(pose, "output");
                    assert!(out.starts_with(set_name));
                    bound_actions.insert(out.to_string());
                }
            }
            if let Some(sources) = set_val.get("sources").and_then(JsonValue::as_array) {
                for src in sources {
                    let path = str_field(src, "path");
                    assert!(!path.contains("/input/system"));
                    let inputs = src.get("inputs").and_then(JsonValue::as_object).unwrap();
                    for input_val in inputs.values() {
                        let out = str_field(input_val, "output");
                        assert!(
                            out.starts_with(set_name),
                            "{file}: {out} outside {set_name}"
                        );
                        assert!(defined_actions.contains(out), "{file}: unknown {out}");
                        bound_actions.insert(out.to_string());
                    }
                }
            }
            if let Some(haptics) = set_val.get("haptics").and_then(JsonValue::as_array) {
                for haptic in haptics {
                    let path = str_field(haptic, "path");
                    assert!(!path.contains("/input/system"));
                    let out = str_field(haptic, "output");
                    assert!(
                        out.starts_with(set_name),
                        "{file}: {out} outside {set_name}"
                    );
                    assert!(defined_actions.contains(out), "{file}: unknown {out}");
                    bound_actions.insert(out.to_string());
                }
            }
        }
        assert_eq!(bound_actions, defined_actions, "{file} binds all actions");
    }
}
