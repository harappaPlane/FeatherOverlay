use std::path::Path;
use std::time::Duration;

use domain::OverlayId;
use vr_openvr::openvr_capi::{
    OpenVrLibrary, VR_INIT_ERROR_INIT_HMD_NOT_FOUND, VR_INIT_ERROR_INIT_NOT_INITIALIZED,
    VR_INIT_ERROR_IPC_CONNECT_FAILED, VR_INIT_ERROR_NONE,
};
use vr_openvr::{VrContext, VrError, is_retryable_init_error};

#[test]
fn missing_or_invalid_dll_returns_error_without_panicking() {
    let missing_path = Path::new("target/definitely_missing_dir/missing_openvr_api.dll");

    let lib_err = OpenVrLibrary::load_from(missing_path)
        .err()
        .expect("missing DLL path must return Err");
    assert!(matches!(lib_err, VrError::LibraryLoadFailed(_)));
    assert!(!lib_err.is_retryable());
    assert!(lib_err.to_string().contains("openvr_api.dll"));

    let ctx_err = VrContext::init_from_dll(missing_path)
        .err()
        .expect("missing DLL path must return Err from VrContext::init_from_dll");
    assert!(matches!(ctx_err, VrError::LibraryLoadFailed(_)));
    assert!(!ctx_err.is_retryable());

    // Passing a real non-DLL file (Cargo.toml) must also fail safely without panicking.
    let non_dll_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let non_dll_err = OpenVrLibrary::load_from(&non_dll_path)
        .err()
        .expect("non-DLL file must fail to load");
    assert!(matches!(non_dll_err, VrError::LibraryLoadFailed(_)));
}

#[test]
fn init_with_retry_cancellation_and_error_classification() {
    let cancelled = VrContext::init_with_retry(Duration::from_millis(1), Some(3), || true)
        .err()
        .expect("immediate cancellation must return Err");
    assert_eq!(cancelled, VrError::InitCancelled);

    assert!(is_retryable_init_error(VR_INIT_ERROR_INIT_HMD_NOT_FOUND));
    assert!(is_retryable_init_error(VR_INIT_ERROR_INIT_NOT_INITIALIZED));
    assert!(is_retryable_init_error(VR_INIT_ERROR_IPC_CONNECT_FAILED));
    assert!(!is_retryable_init_error(VR_INIT_ERROR_NONE));
    assert!(!is_retryable_init_error(9999));

    let retryable_err = VrError::InitFailed {
        code: VR_INIT_ERROR_INIT_HMD_NOT_FOUND,
        retryable: true,
    };
    assert!(retryable_err.is_retryable());

    let fatal_err = VrError::InitFailed {
        code: 100,
        retryable: false,
    };
    assert!(!fatal_err.is_retryable());

    // Ensure Display implementations for all variants format cleanly.
    let samples = [
        VrError::SymbolNotFound("VR_InitInternal2".into()),
        VrError::InterfaceUnavailable {
            name: "IVROverlay_027",
            code: 1,
        },
        VrError::OverlayError {
            op: "CreateOverlay",
            code: 2,
        },
        VrError::InputError {
            op: "UpdateActionState",
            code: 3,
        },
        VrError::ApplicationError {
            op: "AddApplicationManifest",
            code: 4,
        },
        VrError::InvalidPath("bad".into()),
        VrError::InvalidArgument("null"),
        VrError::OverlayNotCreated(OverlayId::Desktop),
        VrError::InitCancelled,
    ];
    for err in samples {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn path_to_cstring_validates_paths() {
    let ok = vr_openvr::context::path_to_cstring(Path::new("assets/actions.json"))
        .expect("valid UTF-8 path must convert to CString");
    assert_eq!(ok.to_str().unwrap(), "assets/actions.json");

    let bad = vr_openvr::context::path_to_cstring(Path::new("bad\0path"))
        .expect_err("path with interior NUL must fail");
    assert!(matches!(bad, VrError::InvalidPath(_)));
}
