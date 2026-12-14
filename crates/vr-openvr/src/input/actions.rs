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

pub(crate) fn read_digital(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> bool {
    let Some(f) = input.GetDigitalActionData else {
        return false;
    };
    let mut data = InputDigitalActionData_t::default();
    let sz = std::mem::size_of::<InputDigitalActionData_t>() as u32;
    // SAFETY: `data` and `sz` match `InputDigitalActionData_t`.
    let err = unsafe { f(action, &mut data, sz, source) };
    err == VR_INPUT_ERROR_NONE && data.bActive && data.bState
}

pub(crate) fn read_analog(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> InputAnalogActionData_t {
    let Some(f) = input.GetAnalogActionData else {
        return InputAnalogActionData_t::default();
    };
    let mut data = InputAnalogActionData_t::default();
    let sz = std::mem::size_of::<InputAnalogActionData_t>() as u32;
    // SAFETY: `data` and `sz` match `InputAnalogActionData_t`.
    let err = unsafe { f(action, &mut data, sz, source) };
    if err == VR_INPUT_ERROR_NONE && data.bActive {
        data
    } else {
        InputAnalogActionData_t::default()
    }
}

pub(crate) fn read_pose(
    input: &VR_IVRInput_FnTable,
    action: VRActionHandle_t,
    source: VRInputValueHandle_t,
) -> Option<Affine3A> {
    let f = input.GetPoseActionDataForNextFrame?;
    let mut data = InputPoseActionData_t::default();
    let sz = std::mem::size_of::<InputPoseActionData_t>() as u32;
    // SAFETY: `data` and `sz` match `InputPoseActionData_t`.
    let err = unsafe { f(action, TRACKING_UNIVERSE_STANDING, &mut data, sz, source) };
    if err != VR_INPUT_ERROR_NONE || !data.bActive {
        return None;
    }
    tracked_pose_to_affine(&data.pose)
}
