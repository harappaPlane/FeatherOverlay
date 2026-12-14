mod actions;
pub mod pose;

use std::ffi::CStr;
use std::path::Path;

use arrayvec::ArrayVec;
use domain::{ControllerSample, DeviceBattery, FrameInput, MAX_TRACKED_DEVICES};
use glam::{Affine3A, Vec2};

use crate::context::{VrContext, path_to_cstring};
use crate::error::{VrError, VrResult};
use crate::input::actions::{
    get_action, get_action_set, get_input_source, read_analog, read_digital, read_pose,
};
use crate::input::pose::poll_hmd_pose;
use crate::openvr_capi::{
    INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE, VR_INPUT_ERROR_NONE,
    VR_IVRInput_FnTable, VRActionHandle_t, VRActionSetHandle_t, VRActiveActionSet_t,
    VRInputValueHandle_t,
};

/// Always-active low-priority action set path.
pub const ACTION_SET_GLOBAL: &CStr = c"/actions/global";
/// High-priority action set active during hover/click/grab/wrist interactions.
pub const ACTION_SET_OVERLAY_ACTIVE: &CStr = c"/actions/overlay_active";

/// Priority for `/actions/global`.
pub const PRIORITY_GLOBAL: i32 = 0;
/// Priority for `/actions/overlay_active` (suppresses input leakage into VR games).
pub const PRIORITY_OVERLAY_ACTIVE: i32 = 0x0100_0000;

const SOURCE_LEFT_HAND: &CStr = c"/user/hand/left";
const SOURCE_RIGHT_HAND: &CStr = c"/user/hand/right";

const ACT_POSE_HAND: &CStr = c"/actions/global/in/pose_hand";
const ACT_TOGGLE_OVERLAY: &CStr = c"/actions/global/in/toggle_overlay";
const ACT_TOGGLE_KEYBOARD: &CStr = c"/actions/global/in/toggle_keyboard";
const ACT_GRAB: &CStr = c"/actions/global/in/grab";
const ACT_SWITCH_MONITOR: &CStr = c"/actions/global/in/switch_monitor";
const ACT_RESET_OVERLAY_POSE: &CStr = c"/actions/global/in/reset_overlay_pose";
const ACT_TRIGGER: &CStr = c"/actions/overlay_active/in/trigger";
const ACT_RIGHT_CLICK_MOD: &CStr = c"/actions/overlay_active/in/right_click_mod";
const ACT_SCROLL_OR_DEPTH: &CStr = c"/actions/overlay_active/in/scroll_or_depth";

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

/// Adapter around OpenVR `IVRInput` managing the 2-tier ActionSet and building `FrameInput`.
pub struct VrInputAdapter {
    set_global: VRActionSetHandle_t,
    set_overlay_active: VRActionSetHandle_t,
    left_source: VRInputValueHandle_t,
    right_source: VRInputValueHandle_t,
    pose_hand: VRActionHandle_t,
    toggle_overlay: VRActionHandle_t,
    toggle_keyboard: VRActionHandle_t,
    grab: VRActionHandle_t,
    switch_monitor: VRActionHandle_t,
    reset_overlay_pose: VRActionHandle_t,
    trigger: VRActionHandle_t,
    right_click_mod: VRActionHandle_t,
    scroll_or_depth: VRActionHandle_t,
}

impl VrInputAdapter {
    /// Registers `actions.json` and resolves all action set, source, and action handles.
    pub fn new(ctx: &VrContext, manifest_path: &Path) -> VrResult<Self> {
        let c_path = path_to_cstring(manifest_path)?;
        // SAFETY: `input_fn` is valid for the lifetime of `ctx`.
        let input = unsafe { &*ctx.input_fn() };
        let set_manifest = input
            .SetActionManifestPath
            .ok_or(VrError::InterfaceUnavailable {
                name: "IVRInput::SetActionManifestPath",
                code: -1,
            })?;
        // SAFETY: `c_path` is a valid NUL-terminated path string.
        let err = unsafe { set_manifest(c_path.as_ptr()) };
        if err != VR_INPUT_ERROR_NONE {
            return Err(VrError::InputError {
                op: "SetActionManifestPath",
                code: err,
            });
        }

        Ok(Self {
            set_global: get_action_set(input, ACTION_SET_GLOBAL)?,
            set_overlay_active: get_action_set(input, ACTION_SET_OVERLAY_ACTIVE)?,
            left_source: get_input_source(input, SOURCE_LEFT_HAND)?,
            right_source: get_input_source(input, SOURCE_RIGHT_HAND)?,
            pose_hand: get_action(input, ACT_POSE_HAND)?,
            toggle_overlay: get_action(input, ACT_TOGGLE_OVERLAY)?,
            toggle_keyboard: get_action(input, ACT_TOGGLE_KEYBOARD)?,
            grab: get_action(input, ACT_GRAB)?,
            switch_monitor: get_action(input, ACT_SWITCH_MONITOR)?,
            reset_overlay_pose: get_action(input, ACT_RESET_OVERLAY_POSE)?,
            trigger: get_action(input, ACT_TRIGGER)?,
            right_click_mod: get_action(input, ACT_RIGHT_CLICK_MOD)?,
            scroll_or_depth: get_action(input, ACT_SCROLL_OR_DEPTH)?,
        })
    }

    /// Updates OpenVR action sets and builds a per-tick [`FrameInput`] snapshot.
    pub fn poll_frame_input(
        &self,
        ctx: &VrContext,
        now_ms: u64,
        dt_secs: f32,
        high_priority_active: bool,
        batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    ) -> VrResult<FrameInput> {
        // SAFETY: `input_fn` is valid for the lifetime of `ctx`.
        let input = unsafe { &*ctx.input_fn() };
        let update_fn = input
            .UpdateActionState
            .ok_or(VrError::InterfaceUnavailable {
                name: "IVRInput::UpdateActionState",
                code: -1,
            })?;

        let mut active_sets = build_active_action_sets(
            self.set_global,
            self.set_overlay_active,
            high_priority_active,
        );
        // SAFETY: `active_sets` is a valid contiguous buffer of `VRActiveActionSet_t`.
        let err = unsafe {
            update_fn(
                active_sets.as_mut_ptr(),
                std::mem::size_of::<VRActiveActionSet_t>() as u32,
                active_sets.len() as u32,
            )
        };
        if err != VR_INPUT_ERROR_NONE {
            return Err(VrError::InputError {
                op: "UpdateActionState",
                code: err,
            });
        }

        let hmd_pose = poll_hmd_pose(ctx).unwrap_or(Affine3A::IDENTITY);
        let left = self.sample_hand(input, self.left_source, high_priority_active);
        let right = self.sample_hand(input, self.right_source, high_priority_active);

        Ok(FrameInput {
            now_ms,
            dt_secs,
            hmd_pose,
            left,
            right,
            batteries,
        })
    }

    fn sample_hand(
        &self,
        input: &VR_IVRInput_FnTable,
        source: VRInputValueHandle_t,
        high_priority_active: bool,
    ) -> ControllerSample {
        let (valid, pose) = match read_pose(input, self.pose_hand, source) {
            Some(p) => (true, p),
            None => (false, Affine3A::IDENTITY),
        };
        let (trigger_value, right_click_mod, stick) = if high_priority_active {
            let trig = read_analog(input, self.trigger, source).x.clamp(0.0, 1.0);
            let rclick = read_digital(input, self.right_click_mod, source);
            let s = read_analog(input, self.scroll_or_depth, source);
            (trig, rclick, Vec2::new(s.x, s.y))
        } else {
            (0.0, false, Vec2::ZERO)
        };

        ControllerSample {
            valid,
            pose,
            trigger_value,
            right_click_mod,
            grab_pressed: read_digital(input, self.grab, source),
            stick,
            toggle_overlay: read_digital(input, self.toggle_overlay, source),
            toggle_keyboard: read_digital(input, self.toggle_keyboard, source),
            switch_monitor: read_digital(input, self.switch_monitor, source),
            reset_overlay_pose: read_digital(input, self.reset_overlay_pose, source),
        }
    }
}
