use arrayvec::ArrayVec;

use crate::input::{PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE};
use crate::openvr_capi::{
    INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE, VRActionSetHandle_t,
    VRActiveActionSet_t, VRInputValueHandle_t,
};

/// Resolved action set handles for scoped activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopedActionSetHandles {
    pub global: VRActionSetHandle_t,
    pub overlay_active: VRActionSetHandle_t,
    pub overlay_scroll: VRActionSetHandle_t,
    pub overlay_grab_depth: VRActionSetHandle_t,
}

/// Per-tick device scoping and priority policy for overlay action sets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScopedActionSetDevices {
    pub active: Option<VRInputValueHandle_t>,
    /// Optional second high-priority hand for simultaneous dual-hand overlay interaction.
    pub active_secondary: Option<VRInputValueHandle_t>,
    /// Opposite/unscoped hand(s) sampled at global priority without blocking VR input.
    pub passive: Option<VRInputValueHandle_t>,
    pub scroll: Option<VRInputValueHandle_t>,
    pub grab_depth: Option<VRInputValueHandle_t>,
    pub block_vr_input: bool,
}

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
            PRIORITY_OVERLAY_ACTIVE,
        ));
    }
    sets
}

/// Builds the active action set list with per-hand device scoping.
///
/// `global` is always active at priority `0`. `overlay_active` (for the
/// active hand) and `overlay_grab_depth` are raised to overlay priority while
/// `block_vr_input` is set; `overlay_scroll` and the `passive` hand's
/// `overlay_active` entry always stay at priority `0`.
#[must_use]
pub fn build_active_action_sets_scoped(
    handles: ScopedActionSetHandles,
    devices: ScopedActionSetDevices,
) -> ArrayVec<VRActiveActionSet_t, 6> {
    let mut sets = ArrayVec::new();
    sets.push(global_entry(handles.global));
    let overlay_priority = if devices.block_vr_input {
        PRIORITY_OVERLAY_ACTIVE
    } else {
        PRIORITY_GLOBAL
    };
    if let Some(device) = devices.active {
        sets.push(overlay_entry(
            handles.overlay_active,
            device,
            overlay_priority,
        ));
    }
    if let Some(device) = devices
        .active_secondary
        .filter(|device| Some(*device) != devices.active)
    {
        sets.push(overlay_entry(
            handles.overlay_active,
            device,
            overlay_priority,
        ));
    }
    if let Some(device) = devices.passive.filter(|device| {
        Some(*device) != devices.active && Some(*device) != devices.active_secondary
    }) {
        sets.push(overlay_entry(
            handles.overlay_active,
            device,
            PRIORITY_GLOBAL,
        ));
    }
    if let Some(device) = devices.scroll {
        sets.push(overlay_entry(
            handles.overlay_scroll,
            device,
            PRIORITY_GLOBAL,
        ));
    }
    if let Some(device) = devices.grab_depth {
        sets.push(overlay_entry(
            handles.overlay_grab_depth,
            device,
            overlay_priority,
        ));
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

fn overlay_entry(
    set: VRActionSetHandle_t,
    device: VRInputValueHandle_t,
    priority: i32,
) -> VRActiveActionSet_t {
    VRActiveActionSet_t {
        ulActionSet: set,
        ulRestrictedToDevice: device,
        ulSecondaryActionSet: INVALID_ACTION_SET_HANDLE,
        unPadding: 0,
        nPriority: priority,
    }
}
