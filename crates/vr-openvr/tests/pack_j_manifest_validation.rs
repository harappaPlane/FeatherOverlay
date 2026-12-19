use std::path::Path;

use vr_openvr::{VrError, validate_manifest_path};

#[test]
fn relative_manifest_path_returns_invalid_path() {
    let err = validate_manifest_path(Path::new("assets/actions.json"))
        .expect_err("relative manifest path must be rejected");
    assert!(
        matches!(&err, VrError::InvalidPath(_)),
        "expected VrError::InvalidPath, got {err:?}"
    );
    assert!(!err.to_string().is_empty());
}

#[test]
fn relative_manifest_path_variants_are_rejected() {
    for raw in [
        "",
        ".",
        "..",
        "assets/actions.json",
        "assets\\manifest.vrmanifest",
    ] {
        let result = validate_manifest_path(Path::new(raw));
        assert!(
            matches!(&result, Err(VrError::InvalidPath(_))),
            "relative path {raw:?} must return InvalidPath, got {result:?}"
        );
    }
}

#[test]
fn absolute_windows_manifest_path_is_accepted() {
    let result = validate_manifest_path(Path::new(r"C:\vr-overlay\assets\actions.json"));
    assert!(
        result.is_ok(),
        "absolute Windows path must be accepted, got {result:?}"
    );
}
