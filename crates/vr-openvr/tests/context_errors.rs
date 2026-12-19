use std::path::Path;
use std::time::Duration;

use domain::OverlayId;
use vr_openvr::openvr_capi::{
    OpenVrLibrary, VR_INIT_ERROR_INIT_HMD_NOT_FOUND, VR_INIT_ERROR_INIT_NOT_INITIALIZED,
    VR_INIT_ERROR_INIT_REBOOTING_BUSY, VR_INIT_ERROR_IPC_COMPOSITOR_CONNECT_FAILED,
    VR_INIT_ERROR_IPC_COMPOSITOR_INIT_FAILED, VR_INIT_ERROR_IPC_CONNECT_FAILED,
    VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_TARGET_EXITED, VR_INIT_ERROR_IPC_FAILED,
    VR_INIT_ERROR_IPC_SHARED_STATE_INIT_FAILED, VR_INIT_ERROR_NONE,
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

#[test]
fn transient_init_error_constants_match_openvr_v2_5_1() {
    assert_eq!(VR_INIT_ERROR_INIT_REBOOTING_BUSY, 137);
    assert_eq!(VR_INIT_ERROR_IPC_SHARED_STATE_INIT_FAILED, 302);
    assert_eq!(VR_INIT_ERROR_IPC_COMPOSITOR_INIT_FAILED, 303);
    assert_eq!(VR_INIT_ERROR_IPC_FAILED, 305);
    assert_eq!(VR_INIT_ERROR_IPC_COMPOSITOR_CONNECT_FAILED, 306);
    assert_eq!(VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_TARGET_EXITED, 309);
}

#[test]
fn all_twelve_retryable_init_errors_are_accepted() {
    let retryable_codes = [108, 109, 121, 126, 137, 301, 302, 303, 305, 306, 308, 309];
    let mut checked = 0usize;
    for code in retryable_codes {
        assert!(
            is_retryable_init_error(code),
            "expected retryable init error code {code}"
        );
        checked += 1;
    }
    assert_eq!(checked, 12, "every retryable code case must execute");
}

#[test]
fn non_retryable_init_errors_are_rejected() {
    let non_retryable_codes = [0, 100, 101, 105, 133, 304, 307, 9999];
    let mut checked = 0usize;
    for code in non_retryable_codes {
        assert!(
            !is_retryable_init_error(code),
            "expected non-retryable init error code {code}"
        );
        checked += 1;
    }
    assert_eq!(checked, 8, "every non-retryable code case must execute");
}

#[test]
fn init_internal2_returns_u32_token_signature() {
    let _: unsafe fn(&OpenVrLibrary, i32) -> Result<u32, i32> = OpenVrLibrary::init_internal2;
}
