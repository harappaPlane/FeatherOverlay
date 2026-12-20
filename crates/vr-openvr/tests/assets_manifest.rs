#[path = "common/json.rs"]
mod json;
use json::{JsonValue, parse_json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn load_asset_json(name: &str) -> (String, JsonValue) {
    let path = assets_dir().join(name);
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    let parsed = parse_json(&raw).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    (raw, parsed)
}

fn str_field<'a>(v: &'a JsonValue, key: &str) -> &'a str {
    v.get(key).and_then(JsonValue::as_str).unwrap()
}

#[test]
fn actions_json_defines_required_action_sets_actions_and_bindings() {
    let (_raw, doc) = load_asset_json("actions.json");
    let sets: BTreeMap<&str, &str> = doc
        .get("action_sets")
        .and_then(JsonValue::as_array)
        .expect("action_sets array")
        .iter()
        .map(|item| (str_field(item, "name"), str_field(item, "usage")))
        .collect();
    assert_eq!(
        sets.len(),
        3,
        "must define global/overlay_active/overlay_scroll action sets"
    );
    assert_eq!(sets.get("/actions/global"), Some(&"leftright"));
    assert_eq!(sets.get("/actions/overlay_active"), Some(&"leftright"));
    assert_eq!(sets.get("/actions/overlay_scroll"), Some(&"leftright"));

    let actions: BTreeMap<&str, &str> = doc
        .get("actions")
        .and_then(JsonValue::as_array)
        .expect("actions array")
        .iter()
        .map(|item| (str_field(item, "name"), str_field(item, "type")))
        .collect();
    let expected_actions = [
        ("/actions/global/in/pose_hand", "pose"),
        ("/actions/global/in/toggle_overlay", "boolean"),
        ("/actions/overlay_active/in/trigger", "vector1"),
        ("/actions/overlay_active/in/grab", "boolean"),
        ("/actions/overlay_active/in/right_click_mod", "boolean"),
        ("/actions/overlay_scroll/in/scroll_or_depth", "vector2"),
        ("/actions/global/out/haptic", "vibration"),
    ];
    assert_eq!(
        actions.len(),
        expected_actions.len(),
        "must define seven actions"
    );
    for (name, ty) in expected_actions {
        assert_eq!(actions.get(name), Some(&ty), "missing/wrong action {name}");
    }
    assert!(
        !actions.contains_key("/actions/overlay_active/in/scroll_or_depth"),
        "scroll_or_depth must move to /actions/overlay_scroll"
    );

    let bindings = doc
        .get("default_bindings")
        .and_then(JsonValue::as_array)
        .expect("default_bindings array");
    for ctrl in ["knuckles", "oculus_touch", "vive_controller"] {
        assert!(
            bindings
                .iter()
                .any(|b| str_field(b, "controller_type") == ctrl),
            "missing default binding for {ctrl}"
        );
    }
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

#[test]
fn vrmanifest_is_valid_json_with_required_overlay_metadata() {
    let (_raw, doc) = load_asset_json("manifest.vrmanifest");
    assert_eq!(
        doc.get("source").and_then(JsonValue::as_str),
        Some("builtin")
    );
    let apps = doc
        .get("applications")
        .and_then(JsonValue::as_array)
        .expect("applications array");
    assert_eq!(apps.len(), 1);
    let app = &apps[0];
    let field = |k: &str| app.get(k).and_then(JsonValue::as_str);
    assert_eq!(vr_openvr::VR_OVERLAY_APP_KEY, "vr_overlay.desktop_overlay");
    assert_eq!(field("app_key"), Some(vr_openvr::VR_OVERLAY_APP_KEY));
    assert_eq!(
        app.get("is_dashboard_overlay"),
        Some(&JsonValue::Bool(true))
    );
    assert_eq!(field("launch_type"), Some("binary"));
    assert_eq!(field("binary_path_windows"), Some("../vr-overlay.exe"));
    assert_eq!(field("action_manifest_path"), Some("actions.json"));
    let strings = app.get("strings").and_then(JsonValue::as_object).unwrap();
    assert!(strings.contains_key("en_us"));
    assert!(strings.contains_key("ja_jp"));
}
