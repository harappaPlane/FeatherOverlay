mod actions;
mod active_sets;
mod haptic;
pub mod pose;

use std::cell::Cell;
use std::ffi::CStr;
use std::path::Path;

pub use self::active_sets::build_active_action_sets;
use crate::context::{VrContext, path_to_cstring};
use crate::error::{VrError, VrResult};
use crate::input::actions::{
    ACT_GRAB, ACT_POSE_HAND, ACT_RIGHT_CLICK_MOD, ACT_SCROLL_OR_DEPTH, ACT_TOGGLE_OVERLAY,
    ACT_TRIGGER, SOURCE_LEFT_HAND, SOURCE_RIGHT_HAND, get_action, get_action_set, get_input_source,
    read_analog, read_digital, read_pose,
};
pub use crate::input::actions::{ACT_HAPTIC, trigger_haptic_from_table};
use crate::input::pose::poll_device_poses;
use crate::openvr_capi::{
    VR_INPUT_ERROR_NONE, VR_IVRInput_FnTable, VRActionHandle_t, VRActionSetHandle_t,
    VRActiveActionSet_t, VRInputValueHandle_t,
};
use domain::{ControllerSample, DeviceBattery, FrameInput, MAX_TRACKED_DEVICES};
use glam::{Affine3A, Vec2};
/// Always-active low-priority action set path.
pub const ACTION_SET_GLOBAL: &CStr = c"/actions/global";
/// High-priority action set active during hover/click/grab/wrist interactions.
pub const ACTION_SET_OVERLAY_ACTIVE: &CStr = c"/actions/overlay_active";
/// Priority for `/actions/global`.
pub const PRIORITY_GLOBAL: i32 = 0;
/// Priority for `/actions/overlay_active` (suppresses input leakage into VR games).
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
/// Resolves a raw HMD pose, holding the last valid pose through transient tracking loss.
#[must_use]
pub fn resolve_hmd_pose(raw: Option<Affine3A>, last_valid: &mut Affine3A) -> Affine3A {
    match raw {
        Some(p) if p.is_finite() => {
            *last_valid = p;
            p
        }
        _ => *last_valid,
    }
}
/// Adapter around OpenVR `IVRInput` managing the 2-tier ActionSet and building `FrameInput`.
pub struct VrInputAdapter {
    set_global: VRActionSetHandle_t,
    set_overlay_active: VRActionSetHandle_t,
    left_source: VRInputValueHandle_t,
    right_source: VRInputValueHandle_t,
    pose_hand: VRActionHandle_t,
    toggle_overlay: VRActionHandle_t,
    trigger: VRActionHandle_t,
    grab: VRActionHandle_t,
    right_click_mod: VRActionHandle_t,
    scroll_or_depth: VRActionHandle_t,
    haptic: VRActionHandle_t,
    last_hmd_pose: Cell<Affine3A>,
}
impl VrInputAdapter {
    /// Registers `actions.json` and resolves all action set, source, and action handles.
    pub fn new(ctx: &VrContext, manifest_path: &Path) -> VrResult<Self> {
        validate_manifest_path(manifest_path)?;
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
            trigger: get_action(input, ACT_TRIGGER)?,
            grab: get_action(input, ACT_GRAB)?,
            right_click_mod: get_action(input, ACT_RIGHT_CLICK_MOD)?,
            scroll_or_depth: get_action(input, ACT_SCROLL_OR_DEPTH)?,
            haptic: get_action(input, ACT_HAPTIC)?,
            last_hmd_pose: Cell::new(Affine3A::IDENTITY),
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

        let (hmd_raw, left_raw, right_raw) = poll_device_poses(ctx);
        let mut last_hmd_pose = self.last_hmd_pose.get();
        let hmd_pose = resolve_hmd_pose(hmd_raw, &mut last_hmd_pose);
        self.last_hmd_pose.set(last_hmd_pose);
        let left = self.sample_hand(input, self.left_source, high_priority_active, left_raw);
        let right = self.sample_hand(input, self.right_source, high_priority_active, right_raw);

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
        raw_pose: Option<Affine3A>,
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
        let grab_pressed = if high_priority_active {
            read_digital(input, self.grab, source)
        } else {
            false
        };
        ControllerSample {
            valid,
            pose,
            raw_pose,
            trigger_value,
            right_click_mod,
            grab_pressed,
            stick,
            toggle_overlay: read_digital(input, self.toggle_overlay, source),
            toggle_keyboard: false,
            switch_monitor: false,
            reset_overlay_pose: false,
        }
    }
}
