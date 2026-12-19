#[path = "common/json.rs"]
mod json;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use json::{JsonValue, parse_json};

fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn load_asset_json(name: &str) -> (String, JsonValue) {
    let path = assets_dir().join(name);
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    let parsed = parse_json(&raw).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    (raw, parsed)
}

#[test]
fn actions_json_defines_required_action_sets_actions_and_bindings() {
    let (_raw, doc) = load_asset_json("actions.json");

    let sets: BTreeMap<&str, &str> = doc
        .get("action_sets")
        .and_then(JsonValue::as_array)
        .expect("action_sets array")
        .iter()
        .map(|item| {
            let name = item.get("name").and_then(JsonValue::as_str).unwrap();
            let usage = item.get("usage").and_then(JsonValue::as_str).unwrap();
            (name, usage)
        })
        .collect();
    assert_eq!(sets.get("/actions/global"), Some(&"leftright"));
    assert_eq!(sets.get("/actions/overlay_active"), Some(&"leftright"));

    let actions: BTreeMap<&str, &str> = doc
        .get("actions")
        .and_then(JsonValue::as_array)
        .expect("actions array")
        .iter()
        .map(|item| {
            let name = item.get("name").and_then(JsonValue::as_str).unwrap();
            let ty = item.get("type").and_then(JsonValue::as_str).unwrap();
            (name, ty)
        })
        .collect();

    let expected_actions = [
        ("/actions/global/in/pose_hand", "pose"),
        ("/actions/global/in/toggle_overlay", "boolean"),
        ("/actions/overlay_active/in/trigger", "vector1"),
        ("/actions/overlay_active/in/grab", "boolean"),
        ("/actions/overlay_active/in/right_click_mod", "boolean"),
        ("/actions/overlay_active/in/scroll_or_depth", "vector2"),
    ];
    assert_eq!(
        actions.len(),
        expected_actions.len(),
        "actions.json must define only the minimal six actions"
    );
    for (name, ty) in expected_actions {
        assert_eq!(actions.get(name), Some(&ty), "missing/wrong action {name}");
    }

    let bindings = doc
        .get("default_bindings")
        .and_then(JsonValue::as_array)
        .expect("default_bindings array");
    let expected_controllers = ["knuckles", "oculus_touch", "vive_controller"];
    for ctrl in expected_controllers {
        assert!(
            bindings
                .iter()
                .any(|b| b.get("controller_type").and_then(JsonValue::as_str) == Some(ctrl)),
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
        .map(|a| {
            a.get("name")
                .and_then(JsonValue::as_str)
                .unwrap()
                .to_string()
        })
        .collect();

    let default_bindings = actions_doc
        .get("default_bindings")
        .and_then(JsonValue::as_array)
        .unwrap();

    for entry in default_bindings {
        let expected_ctrl = entry
            .get("controller_type")
            .and_then(JsonValue::as_str)
            .unwrap();
        let file = entry
            .get("binding_url")
            .and_then(JsonValue::as_str)
            .unwrap();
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
        assert!(
            !raw.contains("/input/system"),
            "{file} must not bind SteamVR-reserved /input/system"
        );

        let bindings_obj = doc.get("bindings").and_then(JsonValue::as_object).unwrap();
        let mut bound_actions = BTreeSet::new();

        for (set_name, set_val) in bindings_obj {
            if let Some(poses) = set_val.get("poses").and_then(JsonValue::as_array) {
                for pose in poses {
                    let path = pose.get("path").and_then(JsonValue::as_str).unwrap();
                    assert!(!path.contains("/input/system"));
                    let out = pose.get("output").and_then(JsonValue::as_str).unwrap();
                    assert!(out.starts_with(set_name));
                    bound_actions.insert(out.to_string());
                }
            }
            if let Some(sources) = set_val.get("sources").and_then(JsonValue::as_array) {
                for src in sources {
                    let path = src.get("path").and_then(JsonValue::as_str).unwrap();
                    assert!(!path.contains("/input/system"));
                    let inputs = src.get("inputs").and_then(JsonValue::as_object).unwrap();
                    for input_val in inputs.values() {
                        let out = input_val.get("output").and_then(JsonValue::as_str).unwrap();
                        assert!(
                            out.starts_with(set_name),
                            "{file}: {out} outside {set_name}"
                        );
                        assert!(
                            defined_actions.contains(out),
                            "{file}: unknown action {out}"
                        );
                        bound_actions.insert(out.to_string());
                    }
                }
            }
        }

        assert_eq!(
            bound_actions, defined_actions,
            "{file} must bind every action from actions.json"
        );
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
