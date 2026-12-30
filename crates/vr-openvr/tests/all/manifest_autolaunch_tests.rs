use std::cell::RefCell;
use std::ffi::{CStr, c_char};

use vr_openvr::openvr_capi::VR_IVRApplications_FnTable;
use vr_openvr::{VR_OVERLAY_APP_KEY, VrError, set_application_auto_launch_from_table};

#[derive(Default)]
struct MockState {
    calls: Vec<(String, bool)>,
    result_code: i32,
}

thread_local! {
    static MOCK: RefCell<MockState> = RefCell::new(MockState::default());
}

unsafe extern "system" fn mock_set_auto_launch(app_key: *const c_char, auto_launch: bool) -> i32 {
    assert!(!app_key.is_null(), "app_key must not be null");
    let key = unsafe { CStr::from_ptr(app_key) }
        .to_str()
        .expect("app_key must be valid UTF-8")
        .to_owned();
    MOCK.with(|cell| {
        let mut state = cell.borrow_mut();
        state.calls.push((key, auto_launch));
        state.result_code
    })
}

fn table_with(
    set_fn: Option<unsafe extern "system" fn(*const c_char, bool) -> i32>,
) -> VR_IVRApplications_FnTable {
    let mut table: VR_IVRApplications_FnTable = unsafe { std::mem::zeroed() };
    table.SetApplicationAutoLaunch = set_fn;
    table
}

fn reset_mock(result_code: i32) {
    MOCK.with(|cell| {
        *cell.borrow_mut() = MockState {
            calls: Vec::new(),
            result_code,
        };
    });
}

#[test]
fn set_auto_launch_invokes_callback_with_exact_app_key_and_flag() {
    assert_eq!(VR_OVERLAY_APP_KEY, "vr_overlay.desktop_overlay");
    reset_mock(0);
    let table = table_with(Some(mock_set_auto_launch));

    assert_eq!(
        set_application_auto_launch_from_table(&table, VR_OVERLAY_APP_KEY, true),
        Ok(())
    );
    MOCK.with(|cell| {
        let state = cell.borrow();
        assert_eq!(state.calls.len(), 1);
        assert_eq!(
            state.calls[0],
            ("vr_overlay.desktop_overlay".to_owned(), true)
        );
    });

    reset_mock(0);
    assert_eq!(
        set_application_auto_launch_from_table(&table, VR_OVERLAY_APP_KEY, false),
        Ok(())
    );
    MOCK.with(|cell| {
        let state = cell.borrow();
        assert_eq!(state.calls.len(), 1);
        assert_eq!(
            state.calls[0],
            ("vr_overlay.desktop_overlay".to_owned(), false)
        );
    });
}

#[test]
fn set_auto_launch_propagates_error_code_and_missing_interface() {
    reset_mock(42);
    let table = table_with(Some(mock_set_auto_launch));
    assert_eq!(
        set_application_auto_launch_from_table(&table, VR_OVERLAY_APP_KEY, true),
        Err(VrError::ApplicationError {
            op: "SetApplicationAutoLaunch",
            code: 42,
        })
    );
    MOCK.with(|cell| assert_eq!(cell.borrow().calls.len(), 1));

    let missing = table_with(None);
    let err = set_application_auto_launch_from_table(&missing, VR_OVERLAY_APP_KEY, true)
        .expect_err("missing SetApplicationAutoLaunch must return Err");
    assert!(
        matches!(err, VrError::InterfaceUnavailable { .. }),
        "expected InterfaceUnavailable, got {err:?}"
    );
}

#[test]
fn set_auto_launch_rejects_empty_and_interior_nul_app_keys() {
    for bad in ["", "vr_overlay\0.desktop", "\0"] {
        reset_mock(0);
        let table = table_with(Some(mock_set_auto_launch));
        let err = set_application_auto_launch_from_table(&table, bad, true)
            .expect_err("invalid app_key must return Err");
        assert!(!err.to_string().is_empty());
        MOCK.with(|cell| {
            assert!(
                cell.borrow().calls.is_empty(),
                "callback must not run for invalid app_key {bad:?}"
            );
        });
    }
}
