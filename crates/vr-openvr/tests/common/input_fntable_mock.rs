//! Mock `VR_IVRInput_FnTable` helpers for FFI boundary tests.

use std::cell::RefCell;
use std::mem::size_of;

use glam::{Vec2, Vec3};
use vr_openvr::HandActionHandles;
use vr_openvr::openvr_capi::{
    InputAnalogActionData_t, InputDigitalActionData_t, InputPoseActionData_t, VR_INPUT_ERROR_NONE,
    VR_IVRInput_FnTable, VRActionHandle_t, VRInputValueHandle_t,
};

pub const HANDLE_POSE: VRActionHandle_t = 1;
pub const HANDLE_TRIGGER: VRActionHandle_t = 2;
pub const HANDLE_RIGHT_CLICK: VRActionHandle_t = 3;
pub const HANDLE_GRAB: VRActionHandle_t = 4;
pub const HANDLE_SCROLL: VRActionHandle_t = 5;
pub const HANDLE_GRAB_DEPTH: VRActionHandle_t = 6;
pub const HANDLE_TOGGLE: VRActionHandle_t = 7;
pub const TEST_SOURCE: VRInputValueHandle_t = 0x5A5A;
pub const SIZE_DIGITAL: u32 = size_of::<InputDigitalActionData_t>() as u32;
pub const SIZE_ANALOG: u32 = size_of::<InputAnalogActionData_t>() as u32;
pub const SIZE_POSE: u32 = size_of::<InputPoseActionData_t>() as u32;

pub type ActionCall = (VRActionHandle_t, u32, VRInputValueHandle_t);
pub type PoseCall = (VRActionHandle_t, i32, f32, u32, VRInputValueHandle_t);

struct MockState {
    err: i32,
    digital_active: [u8; 8],
    digital_state: [u8; 8],
    analog_active: [u8; 8],
    analog_xy: [Vec2; 8],
    pose_active: [u8; 8],
    pose_valid: [u8; 8],
    pose_connected: [u8; 8],
    pose_t: [Vec3; 8],
    digital_calls: Vec<ActionCall>,
    analog_calls: Vec<ActionCall>,
    pose_calls: Vec<PoseCall>,
}

impl MockState {
    fn fresh() -> Self {
        Self {
            err: VR_INPUT_ERROR_NONE,
            digital_active: [0; 8],
            digital_state: [0; 8],
            analog_active: [0; 8],
            analog_xy: [Vec2::ZERO; 8],
            pose_active: [1; 8],
            pose_valid: [1; 8],
            pose_connected: [1; 8],
            pose_t: [Vec3::new(1.0, 2.0, -3.0); 8],
            digital_calls: Vec::new(),
            analog_calls: Vec::new(),
            pose_calls: Vec::new(),
        }
    }
}

thread_local! {
    static MOCK: RefCell<MockState> = RefCell::new(MockState::fresh());
}

fn with_mock<R>(f: impl FnOnce(&mut MockState) -> R) -> R {
    MOCK.with(|cell| f(&mut cell.borrow_mut()))
}

pub fn reset_mock() {
    MOCK.with(|cell| *cell.borrow_mut() = MockState::fresh());
}

pub fn set_err(err: i32) {
    with_mock(|s| s.err = err);
}
pub fn set_digital(handle: VRActionHandle_t, active: u8, state: u8) {
    with_mock(|s| {
        let i = handle as usize;
        s.digital_active[i] = active;
        s.digital_state[i] = state;
    });
}
pub fn set_analog(handle: VRActionHandle_t, active: u8, x: f32, y: f32) {
    with_mock(|s| {
        let i = handle as usize;
        s.analog_active[i] = active;
        s.analog_xy[i] = Vec2::new(x, y);
    });
}
pub fn set_pose_active(handle: VRActionHandle_t, active: u8) {
    with_mock(|s| s.pose_active[handle as usize] = active);
}
pub fn digital_calls() -> Vec<ActionCall> {
    with_mock(|s| std::mem::take(&mut s.digital_calls))
}
pub fn analog_calls() -> Vec<ActionCall> {
    with_mock(|s| std::mem::take(&mut s.analog_calls))
}
pub fn pose_calls() -> Vec<PoseCall> {
    with_mock(|s| std::mem::take(&mut s.pose_calls))
}
pub fn call_counts() -> (usize, usize, usize) {
    with_mock(|s| {
        (
            s.pose_calls.len(),
            s.analog_calls.len(),
            s.digital_calls.len(),
        )
    })
}
pub fn handles() -> HandActionHandles {
    HandActionHandles {
        pose_hand: HANDLE_POSE,
        trigger: HANDLE_TRIGGER,
        right_click_mod: HANDLE_RIGHT_CLICK,
        grab: HANDLE_GRAB,
        scroll: HANDLE_SCROLL,
        grab_depth: HANDLE_GRAB_DEPTH,
        toggle_overlay: HANDLE_TOGGLE,
    }
}

unsafe extern "system" fn mock_digital(
    action: VRActionHandle_t,
    data: *mut InputDigitalActionData_t,
    size: u32,
    source: VRInputValueHandle_t,
) -> i32 {
    with_mock(|s| {
        s.digital_calls.push((action, size, source));
        let i = action as usize;
        let d = unsafe { &mut *data };
        d.bActive = s.digital_active[i];
        d.bState = s.digital_state[i];
        s.err
    })
}

unsafe extern "system" fn mock_analog(
    action: VRActionHandle_t,
    data: *mut InputAnalogActionData_t,
    size: u32,
    source: VRInputValueHandle_t,
) -> i32 {
    with_mock(|s| {
        s.analog_calls.push((action, size, source));
        let i = action as usize;
        let d = unsafe { &mut *data };
        d.bActive = s.analog_active[i];
        d.x = s.analog_xy[i].x;
        d.y = s.analog_xy[i].y;
        s.err
    })
}

unsafe extern "system" fn mock_pose(
    action: VRActionHandle_t,
    origin: i32,
    predicted: f32,
    data: *mut InputPoseActionData_t,
    size: u32,
    source: VRInputValueHandle_t,
) -> i32 {
    with_mock(|s| {
        s.pose_calls.push((action, origin, predicted, size, source));
        let i = action as usize;
        let d = unsafe { &mut *data };
        d.bActive = s.pose_active[i];
        d.pose.bPoseIsValid = s.pose_valid[i];
        d.pose.bDeviceIsConnected = s.pose_connected[i];
        let t = s.pose_t[i];
        d.pose.mDeviceToAbsoluteTracking.m = [
            [1.0, 0.0, 0.0, t.x],
            [0.0, 1.0, 0.0, t.y],
            [0.0, 0.0, 1.0, t.z],
        ];
        s.err
    })
}

pub fn empty_table() -> VR_IVRInput_FnTable {
    // SAFETY: `VR_IVRInput_FnTable` only contains `Option<fn>` slots; zero means `None`.
    unsafe { std::mem::zeroed() }
}

pub fn full_table() -> VR_IVRInput_FnTable {
    let mut table = empty_table();
    table.GetDigitalActionData = Some(mock_digital);
    table.GetAnalogActionData = Some(mock_analog);
    table.GetPoseActionDataRelativeToNow = Some(mock_pose);
    table
}
