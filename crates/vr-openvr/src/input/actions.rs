use std::ffi::CStr;

use glam::Affine3A;

use crate::error::{VrError, VrResult};
use crate::input::pose::tracked_pose_to_affine;
use crate::openvr_capi::{
    INVALID_ACTION_HANDLE, INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE,
    InputAnalogActionData_t, InputDigitalActionData_t, InputPoseActionData_t,
    TRACKING_UNIVERSE_STANDING, VR_INPUT_ERROR_NONE, VR_IVRInput_FnTable, VRActionHandle_t,
    VRActionSetHandle_t, VRInputValueHandle_t,
};

pub(crate) const SOURCE_LEFT_HAND: &CStr = c"/user/hand/left";
pub(crate) const SOURCE_RIGHT_HAND: &CStr = c"/user/hand/right";

pub(crate) const ACT_POSE_HAND: &CStr = c"/actions/global/in/pose_hand";
pub(crate) const ACT_TOGGLE_OVERLAY: &CStr = c"/actions/global/in/toggle_overlay";
pub(crate) const ACT_TRIGGER: &CStr = c"/actions/overlay_active/in/trigger";
pub(crate) const ACT_GRAB: &CStr = c"/actions/overlay_active/in/grab";
pub(crate) const ACT_RIGHT_CLICK_MOD: &CStr = c"/actions/overlay_active/in/right_click_mod";
pub(crate) const ACT_SCROLL: &CStr = c"/actions/overlay_scroll/in/scroll";
pub(crate) const ACT_GRAB_DEPTH: &CStr = c"/actions/overlay_grab_depth/in/grab_depth";
pub const ACT_HAPTIC: &CStr = c"/actions/global/out/haptic";
/// Scroll action set path, scoped to the hand that needs it.
pub const ACTION_SET_OVERLAY_SCROLL: &CStr = c"/actions/overlay_scroll";
/// Grab-depth action set path, scoped to the hand that needs it.
pub const ACTION_SET_OVERLAY_GRAB_DEPTH: &CStr = c"/actions/overlay_grab_depth";

pub(crate) fn get_action_set(
    input: &VR_IVRInput_FnTable,
    path: &CStr,
) -> VrResult<VRActionSetHandle_t> {
    let f = input
        .GetActionSetHandle
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVRInput::GetActionSetHandle",
            code: -1,
        })?;
    let mut handle = INVALID_ACTION_SET_HANDLE;
    // SAFETY: `path` is a valid static CStr and `handle` is a valid out-pointer.
    let err = unsafe { f(path.as_ptr(), &mut handle) };
    if err != VR_INPUT_ERROR_NONE {
        return Err(VrError::InputError {
            op: "GetActionSetHandle",
            code: err,
        });
    }
    Ok(handle)
}

pub(crate) fn get_action(input: &VR_IVRInput_FnTable, path: &CStr) -> VrResult<VRActionHandle_t> {
    let f = input.GetActionHandle.ok_or(VrError::InterfaceUnavailable {
        name: "IVRInput::GetActionHandle",
        code: -1,
    })?;
    let mut handle = INVALID_ACTION_HANDLE;
    // SAFETY: `path` is a valid static CStr and `handle` is a valid out-pointer.
    let err = unsafe { f(path.as_ptr(), &mut handle) };
    if err != VR_INPUT_ERROR_NONE {
        return Err(VrError::InputError {
            op: "GetActionHandle",
            code: err,
        });
    }
    Ok(handle)
}

pub(crate) fn get_input_source(
    input: &VR_IVRInput_FnTable,
    path: &CStr,
) -> VrResult<VRInputValueHandle_t> {
    let f = input
        .GetInputSourceHandle
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVRInput::GetInputSourceHandle",
            code: -1,
        })?;
    let mut handle = INVALID_INPUT_VALUE_HANDLE;
    // SAFETY: `path` is a valid static CStr and `handle` is a valid out-pointer.
    let err = unsafe { f(path.as_ptr(), &mut handle) };
    if err != VR_INPUT_ERROR_NONE {
        return Err(VrError::InputError {
            op: "GetInputSourceHandle",
            code: err,
        });
    }
    Ok(handle)
}

/// Reads a digital action and returns `(active, state)`.
pub fn read_digital_state(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> (bool, bool) {
    let Some(f) = input.GetDigitalActionData else {
        return (false, false);
    };
    let mut data = InputDigitalActionData_t::default();
    let sz = std::mem::size_of::<InputDigitalActionData_t>() as u32;
    // SAFETY: `data` and `sz` match `InputDigitalActionData_t`.
    let err = unsafe { f(action, &mut data, sz, source) };
    let active = err == VR_INPUT_ERROR_NONE && data.bActive != 0;
    (active, active && data.bState != 0)
}

/// Reads a digital action's current pressed state.
pub fn read_digital(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> bool {
    read_digital_state(input, action, source).1
}

/// Reads an analog action and returns `(active, data)`.
pub fn read_analog_state(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> (bool, InputAnalogActionData_t) {
    let Some(f) = input.GetAnalogActionData else {
        return (false, InputAnalogActionData_t::default());
    };
    let mut data = InputAnalogActionData_t::default();
    let sz = std::mem::size_of::<InputAnalogActionData_t>() as u32;
    // SAFETY: `data` and `sz` match `InputAnalogActionData_t`.
    let err = unsafe { f(action, &mut data, sz, source) };
    if err == VR_INPUT_ERROR_NONE && data.bActive != 0 {
        (true, data)
    } else {
        (false, InputAnalogActionData_t::default())
    }
}

/// Reads an analog action's current data.
pub fn read_analog(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> InputAnalogActionData_t {
    read_analog_state(input, action, source).1
}

/// Reads a pose action relative to now and converts it to an affine transform.
pub fn read_pose(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> Option<Affine3A> {
    // Overlay apps do not call IVRCompositor::WaitGetPoses, so query pose relative to now.
    let f = input.GetPoseActionDataRelativeToNow?;
    let mut data = InputPoseActionData_t::default();
    let sz = std::mem::size_of::<InputPoseActionData_t>() as u32;
    // SAFETY: `data` and `sz` match `InputPoseActionData_t`.
    let err = unsafe {
        f(
            action,
            TRACKING_UNIVERSE_STANDING,
            0.0,
            &mut data,
            sz,
            source,
        )
    };
    if err != VR_INPUT_ERROR_NONE || data.bActive == 0 {
        return None;
    }
    tracked_pose_to_affine(&data.pose)
}

/// Triggers a haptic vibration pulse for a resolved action and restricted input source.
pub fn trigger_haptic_from_table(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    restrict_to_device: VRInputValueHandle_t,
    duration_secs: f32,
    frequency_hz: f32,
    amplitude: f32,
) -> VrResult<()> {
    let f = input
        .TriggerHapticVibrationAction
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVRInput::TriggerHapticVibrationAction",
            code: -1,
        })?;
    // SAFETY: `action` and `restrict_to_device` are resolved OpenVR handles.
    let err = unsafe {
        f(
            action,
            0.0,
            duration_secs,
            frequency_hz,
            amplitude,
            restrict_to_device,
        )
    };
    if err == VR_INPUT_ERROR_NONE {
        Ok(())
    } else {
        Err(VrError::InputError {
            op: "TriggerHapticVibrationAction",
            code: err,
        })
    }
}
