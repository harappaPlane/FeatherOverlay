use arrayvec::ArrayVec;

use crate::input::{PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE};
use crate::openvr_capi::{
    INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE, VRActionSetHandle_t, VRActiveActionSet_t,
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
