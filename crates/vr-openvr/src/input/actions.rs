use std::ffi::CStr;

use arrayvec::ArrayVec;
use glam::Affine3A;

use crate::error::{VrError, VrResult};
use crate::input::pose::tracked_pose_to_affine;
use crate::input::{PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE};
use crate::openvr_capi::{
    INVALID_ACTION_HANDLE, INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE,
    InputAnalogActionData_t, InputDigitalActionData_t, InputPoseActionData_t,
    TRACKING_UNIVERSE_STANDING, VR_INPUT_ERROR_NONE, VR_IVRInput_FnTable, VRActionHandle_t,
    VRActionSetHandle_t, VRActiveActionSet_t, VRInputValueHandle_t,
};

/// Builds the active `VRActiveActionSet_t` list for `IVRInput::UpdateActionState`.
///
/// Always includes `global_set` at priority `0`; adds `overlay_active_set` at
/// priority `0x0100_0000` only while `high_priority_active` is `true`.
#[must_use]
pub fn build_active_action_sets(
    global_set: VRActionSetHandle_t,
    overlay_active_set: VRActionSetHandle_t,
    high_priority_active: bool,
) -> ArrayVec<VRActiveActionSet_t, 2> {
    let mut sets = ArrayVec::new();
    sets.push(VRActiveActionSet_t {
        ulActionSet: global_set,
        ulRestrictedToDevice: INVALID_INPUT_VALUE_HANDLE,
        ulSecondaryActionSet: INVALID_ACTION_SET_HANDLE,
        unPadding: 0,
        nPriority: PRIORITY_GLOBAL,
    });
    if high_priority_active {
        sets.push(VRActiveActionSet_t {
            ulActionSet: overlay_active_set,
            ulRestrictedToDevice: INVALID_INPUT_VALUE_HANDLE,
            ulSecondaryActionSet: INVALID_ACTION_SET_HANDLE,
            unPadding: 0,
            nPriority: PRIORITY_OVERLAY_ACTIVE,
        });
    }
    sets
}

pub(crate) const SOURCE_LEFT_HAND: &CStr = c"/user/hand/left";
pub(crate) const SOURCE_RIGHT_HAND: &CStr = c"/user/hand/right";

pub(crate) const ACT_POSE_HAND: &CStr = c"/actions/global/in/pose_hand";
pub(crate) const ACT_TOGGLE_OVERLAY: &CStr = c"/actions/global/in/toggle_overlay";
pub(crate) const ACT_TOGGLE_KEYBOARD: &CStr = c"/actions/global/in/toggle_keyboard";
pub(crate) const ACT_GRAB: &CStr = c"/actions/global/in/grab";
pub(crate) const ACT_SWITCH_MONITOR: &CStr = c"/actions/global/in/switch_monitor";
pub(crate) const ACT_RESET_OVERLAY_POSE: &CStr = c"/actions/global/in/reset_overlay_pose";
pub(crate) const ACT_TRIGGER: &CStr = c"/actions/overlay_active/in/trigger";
pub(crate) const ACT_RIGHT_CLICK_MOD: &CStr = c"/actions/overlay_active/in/right_click_mod";
pub(crate) const ACT_SCROLL_OR_DEPTH: &CStr = c"/actions/overlay_active/in/scroll_or_depth";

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
    if err != VR_INPUT_ERROR_NONE || !data.bActive {
        return None;
    }
    tracked_pose_to_affine(&data.pose)
}
