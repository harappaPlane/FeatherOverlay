mod actions;
mod active_sets;
mod adapter;
mod haptic;
pub mod pose;
mod sample;

use std::cell::Cell;
use std::ffi::CStr;
use std::path::Path;

pub use self::active_sets::{
    ScopedActionSetDevices, ScopedActionSetHandles, build_active_action_sets,
    build_active_action_sets_scoped,
};
pub use self::adapter::PollInputScope;
pub use self::sample::sample_hand_from_table;
use crate::error::{VrError, VrResult};
pub use crate::input::actions::{
    ACT_HAPTIC, ACTION_SET_OVERLAY_GRAB_DEPTH, ACTION_SET_OVERLAY_SCROLL, read_analog,
    read_analog_state, read_digital, read_digital_state, read_pose, trigger_haptic_from_table,
};
use crate::openvr_capi::{VRActionHandle_t, VRActionSetHandle_t, VRInputValueHandle_t};
use glam::Affine3A;

/// Always-active low-priority action set path.
pub const ACTION_SET_GLOBAL: &CStr = c"/actions/global";
/// High-priority action set active during hover/click/grab/wrist interactions.
pub const ACTION_SET_OVERLAY_ACTIVE: &CStr = c"/actions/overlay_active";
/// Priority for `/actions/global`.
pub const PRIORITY_GLOBAL: i32 = 0;
/// Priority for overlay action sets (suppresses input leakage into VR games).
pub const PRIORITY_OVERLAY_ACTIVE: i32 = 0x0100_0000;

/// Validates that an OpenVR action manifest path is absolute before registration.
pub fn validate_manifest_path(manifest_path: &Path) -> VrResult<()> {
    if !manifest_path.is_absolute() {
        return Err(VrError::InvalidPath(format!(
            "action manifest path must be absolute: {}",
            manifest_path.display()
        )));
    }
    Ok(())
}

fn is_valid_hmd_pose(p: Affine3A) -> bool {
    if !p.is_finite() {
        return false;
    }
    let det = p.matrix3.determinant();
    let up_sq = p.matrix3.y_axis.length_squared();
    det.is_finite() && det > 1e-6 && up_sq.is_finite() && up_sq > 1e-6
}

/// Resolves a raw HMD pose, holding the last valid pose through transient tracking loss.
#[must_use]
pub fn resolve_hmd_pose(raw: Option<Affine3A>, last_valid: &mut Affine3A) -> Affine3A {
    match raw {
        Some(p) if is_valid_hmd_pose(p) => {
            *last_valid = p;
            p
        }
        _ => *last_valid,
    }
}

/// Resolved OpenVR action handles required to sample a single controller hand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HandActionHandles {
    pub pose_hand: VRActionHandle_t,
    pub trigger: VRActionHandle_t,
    pub right_click_mod: VRActionHandle_t,
    pub grab: VRActionHandle_t,
    pub scroll: VRActionHandle_t,
    pub grab_depth: VRActionHandle_t,
    pub toggle_overlay: VRActionHandle_t,
}

/// Adapter around OpenVR `IVRInput` managing scoped ActionSets and building `FrameInput`.
pub struct VrInputAdapter {
    set_global: VRActionSetHandle_t,
    set_overlay_active: VRActionSetHandle_t,
    set_overlay_scroll: VRActionSetHandle_t,
    set_overlay_grab_depth: VRActionSetHandle_t,
    left_source: VRInputValueHandle_t,
    right_source: VRInputValueHandle_t,
    pose_hand: VRActionHandle_t,
    toggle_overlay: VRActionHandle_t,
    trigger: VRActionHandle_t,
    grab: VRActionHandle_t,
    right_click_mod: VRActionHandle_t,
    scroll: VRActionHandle_t,
    grab_depth: VRActionHandle_t,
    haptic: VRActionHandle_t,
    last_hmd_pose: Cell<Affine3A>,
    cached_controller_indices: Cell<(u32, u32)>,
    last_role_refresh_ms: Cell<Option<u64>>,
}
