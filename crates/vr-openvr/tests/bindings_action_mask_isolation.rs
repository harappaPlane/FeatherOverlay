#[path = "common/json.rs"]
mod json;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use json::{JsonValue, parse_json};

const ACTIVE: &str = "/actions/overlay_active";
const SCROLL: &str = "/actions/overlay_scroll";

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

fn source_paths(doc: &JsonValue, set: &str, file: &str) -> BTreeSet<String> {
    let paths: BTreeSet<String> = set_sources(doc, set)
        .iter()
        .map(|src| {
            src.get("path")
                .and_then(JsonValue::as_str)
                .expect("source path")
                .to_string()
        })
        .collect();
    assert!(
        !paths.is_empty(),
        "{file}: {set} must bind at least one physical source"
    );
    paths
}

#[test]
fn overlay_active_and_scroll_physical_sources_are_disjoint_for_all_default_bindings() {
    let (_raw, actions_doc) = load("actions.json");
    let default_bindings = actions_doc
        .get("default_bindings")
        .and_then(JsonValue::as_array)
        .expect("default_bindings array");

    let mut checked_files = BTreeSet::new();
    for entry in default_bindings {
        let file = entry
            .get("binding_url")
            .and_then(JsonValue::as_str)
            .expect("binding_url");
        let (_raw, doc) = load(file);
        let active = source_paths(&doc, ACTIVE, file);
        let scroll = source_paths(&doc, SCROLL, file);
        let overlap: Vec<&String> = active.intersection(&scroll).collect();
        assert!(
            overlap.is_empty(),
            "{file}: overlay_active and overlay_scroll share physical sources: {overlap:?}"
        );
        checked_files.insert(file.to_string());
    }

    for expected in [
        "bindings_oculus_touch.json",
        "bindings_knuckles.json",
        "bindings_vive_controller.json",
    ] {
        assert!(
            checked_files.contains(expected),
            "default bindings missing {expected}"
        );
    }
}
