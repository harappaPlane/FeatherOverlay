#[path = "common/json.rs"]
mod json;
use json::{JsonValue, parse_json};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
const GLOBAL: &str = "/actions/global";
const ACTIVE: &str = "/actions/overlay_active";
const SCROLL: &str = "/actions/overlay_scroll";
const GRAB_DEPTH: &str = "/actions/overlay_grab_depth";
const TOGGLE: &str = "/actions/global/in/toggle_overlay";
const RIGHT: &str = "/actions/overlay_active/in/right_click_mod";
const GRAB: &str = "/actions/overlay_active/in/grab";
const SCROLL_OUT: &str = "/actions/overlay_scroll/in/scroll";
const GRAB_DEPTH_OUT: &str = "/actions/overlay_grab_depth/in/grab_depth";

fn load(name: &str) -> (String, JsonValue) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets")
        .join(name);
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    let doc = parse_json(&raw).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    (raw, doc)
}
fn set_sources<'a>(doc: &'a JsonValue, set: &str) -> &'a [JsonValue] {
    doc.get("bindings")
        .and_then(|b| b.get(set))
        .and_then(|s| s.get("sources"))
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("missing sources for {set}"))
}
fn has_binding(doc: &JsonValue, set: &str, path_suffix: &str, kind: &str, output: &str) -> bool {
    set_sources(doc, set).iter().any(|src| {
        let path = src
            .get("path")
            .and_then(JsonValue::as_str)
            .unwrap_or_default();
        let out = src
            .get("inputs")
            .and_then(|i| i.get(kind))
            .and_then(|v| v.get("output"))
            .and_then(JsonValue::as_str);
        path.ends_with(path_suffix) && out == Some(output)
    })
}
fn source_paths(doc: &JsonValue, set: &str) -> BTreeSet<String> {
    set_sources(doc, set)
        .iter()
        .map(|src| {
            src.get("path")
                .and_then(JsonValue::as_str)
                .expect("source path")
                .to_string()
        })
        .collect()
}
fn assert_no_source_overlap(doc: &JsonValue, file: &str) {
    let global = source_paths(doc, GLOBAL);
    let active = source_paths(doc, ACTIVE);
    let overlap: Vec<&String> = global.intersection(&active).collect();
    assert!(overlap.is_empty(), "{file}: overlapping paths: {overlap:?}");
}
fn assert_grab_uses_mode(doc: &JsonValue, file: &str, mode: &str) {
    let mut found = 0_usize;
    for src in set_sources(doc, ACTIVE) {
        let Some(inputs) = src.get("inputs").and_then(JsonValue::as_object) else {
            continue;
        };
        let binds = inputs
            .values()
            .any(|s| s.get("output").and_then(JsonValue::as_str) == Some(GRAB));
        if binds {
            found += 1;
            let actual = src.get("mode").and_then(JsonValue::as_str);
            assert_eq!(actual, Some(mode), "{file}: grab mode");
        }
    }
    assert!(found > 0, "{file}: no grab binding");
}
fn side_path(side: &str, input: &str) -> String {
    format!("/user/hand/{side}/input/{input}")
}
#[test]
fn actions_json_has_expected_actions() {
    let (raw, doc) = load("actions.json");
    let actions = doc
        .get("actions")
        .and_then(JsonValue::as_array)
        .expect("actions array");
    let expected = [
        ("/actions/global/in/pose_hand", "pose"),
        ("/actions/global/in/toggle_overlay", "boolean"),
        ("/actions/overlay_active/in/trigger", "vector1"),
        ("/actions/overlay_active/in/grab", "boolean"),
        ("/actions/overlay_active/in/right_click_mod", "boolean"),
        ("/actions/overlay_scroll/in/scroll", "vector2"),
        ("/actions/overlay_grab_depth/in/grab_depth", "vector2"),
        ("/actions/global/out/haptic", "vibration"),
    ];
    assert_eq!(actions.len(), expected.len());
    for (name, ty) in expected {
        let found = actions.iter().any(|a| {
            a.get("name").and_then(JsonValue::as_str) == Some(name)
                && a.get("type").and_then(JsonValue::as_str) == Some(ty)
        });
        assert!(found, "missing/wrong action {name}");
    }
    for removed in [
        "toggle_keyboard",
        "switch_monitor",
        "reset_overlay_pose",
        "/actions/global/in/grab",
        "/actions/overlay_active/in/scroll_or_depth",
        "/actions/overlay_scroll/in/scroll_or_depth",
        "scroll_or_depth",
    ] {
        assert!(!raw.contains(removed), "removed string present: {removed}");
    }
}
#[test]
fn knuckles_bindings_uses_grab_mode_and_no_source_conflict() {
    let (raw, doc) = load("bindings_knuckles.json");
    assert!(!raw.contains("force_sensor"));
    assert_grab_uses_mode(&doc, "knuckles", "grab");
    for side in ["left", "right"] {
        let a = side_path(side, "a");
        let b = side_path(side, "b");
        assert!(has_binding(&doc, GLOBAL, &a, "double", TOGGLE));
        assert!(has_binding(&doc, ACTIVE, &b, "touch", RIGHT));
        assert!(!has_binding(&doc, ACTIVE, &b, "click", RIGHT));
    }
    assert_no_source_overlap(&doc, "bindings_knuckles.json");
}
#[test]
fn oculus_touch_bindings_x_a_double_and_y_b_right_click() {
    let (_raw, doc) = load("bindings_oculus_touch.json");
    for (path, kind, out) in [
        ("/user/hand/left/input/x", "double", TOGGLE),
        ("/user/hand/right/input/a", "double", TOGGLE),
    ] {
        assert!(has_binding(&doc, GLOBAL, path, kind, out));
    }
    for (path, kind, out) in [
        ("/user/hand/left/input/y", "touch", RIGHT),
        ("/user/hand/right/input/b", "touch", RIGHT),
    ] {
        assert!(has_binding(&doc, ACTIVE, path, kind, out));
        assert!(!has_binding(&doc, ACTIVE, path, "click", out));
    }
    for side in ["left", "right"] {
        let grip = side_path(side, "grip");
        assert!(has_binding(&doc, ACTIVE, &grip, "click", GRAB));
    }
    assert_no_source_overlap(&doc, "bindings_oculus_touch.json");
}
#[test]
fn vive_controller_bindings_no_source_conflict() {
    let (_raw, doc) = load("bindings_vive_controller.json");
    for side in ["left", "right"] {
        let menu = side_path(side, "application_menu");
        assert!(has_binding(&doc, GLOBAL, &menu, "double", TOGGLE));
    }
    let active = source_paths(&doc, ACTIVE);
    for side in ["left", "right"] {
        for input in ["trigger", "grip", "application_menu"] {
            let path = side_path(side, input);
            assert!(active.contains(&path), "missing {path}");
        }
        let menu = side_path(side, "application_menu");
        assert!(has_binding(&doc, ACTIVE, &menu, "click", RIGHT));
        let trackpad = side_path(side, "trackpad");
        assert!(
            !active.contains(&trackpad),
            "trackpad in {ACTIVE}: {trackpad}"
        );
        assert!(has_binding(&doc, SCROLL, &trackpad, "position", SCROLL_OUT));
        assert!(has_binding(
            &doc,
            GRAB_DEPTH,
            &trackpad,
            "position",
            GRAB_DEPTH_OUT
        ));
    }
    let scroll = source_paths(&doc, SCROLL);
    let grab_depth = source_paths(&doc, GRAB_DEPTH);
    for (name, paths) in [
        ("overlay_scroll", &scroll),
        ("overlay_grab_depth", &grab_depth),
    ] {
        let overlap: Vec<&String> = active.intersection(paths).collect();
        assert!(
            overlap.is_empty(),
            "bindings_vive_controller.json: overlay_active overlaps {name}: {overlap:?}"
        );
    }
}
