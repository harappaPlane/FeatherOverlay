use arrayvec::ArrayVec;

use crate::input::{PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE};
use crate::openvr_capi::{
    INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE, VRActionSetHandle_t,
    VRActiveActionSet_t, VRInputValueHandle_t,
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
    sets.push(global_entry(global_set));
    if high_priority_active {
        sets.push(overlay_entry(
            overlay_active_set,
            INVALID_INPUT_VALUE_HANDLE,
        ));
    }
    sets
}

/// Builds the active action set list with per-hand device scoping.
///
/// `global_set` is always active. `overlay_active_set` is restricted to
/// `active_device` and `overlay_scroll_set` to `scroll_device` when present.
#[must_use]
pub fn build_active_action_sets_scoped(
    global_set: VRActionSetHandle_t,
    overlay_active_set: VRActionSetHandle_t,
    overlay_scroll_set: VRActionSetHandle_t,
    active_device: Option<VRInputValueHandle_t>,
    scroll_device: Option<VRInputValueHandle_t>,
) -> ArrayVec<VRActiveActionSet_t, 3> {
    let mut sets = ArrayVec::new();
    sets.push(global_entry(global_set));
    if let Some(device) = active_device {
        sets.push(overlay_entry(overlay_active_set, device));
    }
    if let Some(device) = scroll_device {
        sets.push(overlay_entry(overlay_scroll_set, device));
    }
    sets
}

fn global_entry(set: VRActionSetHandle_t) -> VRActiveActionSet_t {
    VRActiveActionSet_t {
        ulActionSet: set,
        ulRestrictedToDevice: INVALID_INPUT_VALUE_HANDLE,
        ulSecondaryActionSet: INVALID_ACTION_SET_HANDLE,
        unPadding: 0,
        nPriority: PRIORITY_GLOBAL,
    }
}

fn overlay_entry(set: VRActionSetHandle_t, device: VRInputValueHandle_t) -> VRActiveActionSet_t {
    VRActiveActionSet_t {
        ulActionSet: set,
        ulRestrictedToDevice: device,
        ulSecondaryActionSet: INVALID_ACTION_SET_HANDLE,
        unPadding: 0,
        nPriority: PRIORITY_OVERLAY_ACTIVE,
    }
}
