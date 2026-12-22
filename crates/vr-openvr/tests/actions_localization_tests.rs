#[path = "common/json.rs"]
mod json;

use std::fs;
use std::path::PathBuf;

use json::{JsonValue, parse_json};

#[test]
fn actions_json_includes_en_us_and_ja_jp_localization_for_all_actions() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/actions.json");
    let raw = fs::read_to_string(&path).expect("read assets/actions.json");
    let doc = parse_json(&raw).expect("parse assets/actions.json");

    let locs = doc
        .get("localization")
        .and_then(JsonValue::as_array)
        .expect("localization array");

    let required_keys = [
        "/actions/global",
        "/actions/overlay_active",
        "/actions/overlay_scroll",
        "/actions/overlay_grab_depth",
        "/actions/global/in/pose_hand",
        "/actions/global/in/toggle_overlay",
        "/actions/overlay_active/in/trigger",
        "/actions/overlay_active/in/grab",
        "/actions/overlay_active/in/right_click_mod",
        "/actions/overlay_scroll/in/scroll",
        "/actions/overlay_grab_depth/in/grab_depth",
        "/actions/global/out/haptic",
    ];

    for tag in ["en_US", "ja_JP"] {
        let entry = locs
            .iter()
            .find(|e| e.get("language_tag").and_then(JsonValue::as_str) == Some(tag))
            .unwrap_or_else(|| panic!("missing localization entry for {tag}"));
        for key in required_keys {
            let label = entry
                .get(key)
                .and_then(JsonValue::as_str)
                .unwrap_or_else(|| panic!("{tag} missing localized label for {key}"));
            assert!(!label.is_empty(), "{tag} empty label for {key}");
        }
        for legacy in [
            "/actions/overlay_scroll/in/scroll_or_depth",
            "/actions/overlay_active/in/scroll_or_depth",
        ] {
            assert!(
                entry.get(legacy).is_none(),
                "{tag} must not keep legacy scroll_or_depth key {legacy}"
            );
        }
    }

    const { assert!(domain::KEYBOARD_ASPECT_RATIO > 0.0) };
}
