#[path = "common/json.rs"]
mod json;
use json::{JsonValue, parse_json};
use std::collections::BTreeMap;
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
        4,
        "must define global/overlay_active/overlay_scroll/overlay_grab_depth action sets"
    );
    assert_eq!(sets.get("/actions/global"), Some(&"leftright"));
    assert_eq!(sets.get("/actions/overlay_active"), Some(&"leftright"));
    assert_eq!(sets.get("/actions/overlay_scroll"), Some(&"leftright"));
    assert_eq!(sets.get("/actions/overlay_grab_depth"), Some(&"leftright"));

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
        ("/actions/overlay_scroll/in/scroll", "vector2"),
        ("/actions/overlay_grab_depth/in/grab_depth", "vector2"),
        ("/actions/global/out/haptic", "vibration"),
    ];
    assert_eq!(
        actions.len(),
        expected_actions.len(),
        "must define eight actions"
    );
    for (name, ty) in expected_actions {
        assert_eq!(actions.get(name), Some(&ty), "missing/wrong action {name}");
    }
    for legacy in [
        "/actions/overlay_scroll/in/scroll_or_depth",
        "/actions/overlay_active/in/scroll_or_depth",
    ] {
        assert!(
            !actions.contains_key(legacy),
            "legacy action {legacy} must not exist"
        );
    }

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
    assert_eq!(field("binary_path_windows"), Some("../FeatherOverlay.exe"));
    assert_eq!(field("action_manifest_path"), Some("actions.json"));
    let strings = app.get("strings").and_then(JsonValue::as_object).unwrap();
    assert!(strings.contains_key("en_us"));
    assert!(strings.contains_key("ja_jp"));
}
