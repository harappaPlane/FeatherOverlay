use std::cell::RefCell;
use std::mem::{offset_of, size_of};

use vr_openvr::openvr_capi::{
    VR_INPUT_ERROR_NONE, VR_IVRInput_FnTable, VRActionHandle_t, VRInputValueHandle_t,
};
use vr_openvr::{VrError, trigger_haptic_from_table};

type HapticFn =
    unsafe extern "system" fn(VRActionHandle_t, f32, f32, f32, f32, VRInputValueHandle_t) -> i32;
type CallArgs = (VRActionHandle_t, f32, f32, f32, f32, VRInputValueHandle_t);

struct MockState {
    calls: Vec<CallArgs>,
    result_code: i32,
}

thread_local! {
    static MOCK: RefCell<MockState> =
        const { RefCell::new(MockState { calls: Vec::new(), result_code: 0 }) };
}

unsafe extern "system" fn mock_trigger_haptic(
    action: VRActionHandle_t,
    start: f32,
    duration: f32,
    frequency: f32,
    amplitude: f32,
    restrict: VRInputValueHandle_t,
) -> i32 {
    MOCK.with(|cell| {
        let mut s = cell.borrow_mut();
        s.calls
            .push((action, start, duration, frequency, amplitude, restrict));
        s.result_code
    })
}

fn table_with(f: Option<HapticFn>) -> VR_IVRInput_FnTable {
    let mut t: VR_IVRInput_FnTable = unsafe { std::mem::zeroed() };
    t.TriggerHapticVibrationAction = f;
    t
}

fn reset_mock(result_code: i32) {
    MOCK.with(|c| {
        *c.borrow_mut() = MockState {
            calls: Vec::new(),
            result_code,
        };
    });
}

#[test]
fn haptic_fntable_slot_matches_openvr_index_21() {
    let off = offset_of!(VR_IVRInput_FnTable, TriggerHapticVibrationAction);
    assert_eq!(off, 21 * size_of::<usize>());
}

#[test]
fn trigger_haptic_invokes_callback_with_exact_arguments() {
    reset_mock(VR_INPUT_ERROR_NONE);
    let table = table_with(Some(mock_trigger_haptic));
    let (action, restrict) = (0x1122_3344_5566_7788_u64, 0x99AA_BBCC_DDEE_FF00_u64);
    let r = trigger_haptic_from_table(&table, action, restrict, 0.045, 160.0, 0.6);
    assert_eq!(r, Ok(()));
    MOCK.with(|c| {
        let s = c.borrow();
        assert_eq!(s.calls.len(), 1);
        assert_eq!(s.calls[0], (action, 0.0, 0.045, 160.0, 0.6, restrict));
    });
}

#[test]
fn trigger_haptic_propagates_error_and_missing_pointer() {
    reset_mock(42);
    let table = table_with(Some(mock_trigger_haptic));
    let err = trigger_haptic_from_table(&table, 7, 3, 0.02, 120.0, 0.5)
        .expect_err("non-zero EVRInputError must be Err");
    assert!(
        matches!(err, VrError::InputError { code: 42, .. }),
        "{err:?}"
    );
    MOCK.with(|c| assert_eq!(c.borrow().calls.len(), 1));

    let missing = table_with(None);
    let err = trigger_haptic_from_table(&missing, 7, 3, 0.02, 120.0, 0.5)
        .expect_err("missing pointer must be Err");
    assert!(
        matches!(err, VrError::InterfaceUnavailable { .. }),
        "{err:?}"
    );
}
