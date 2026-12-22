use std::cell::Cell;
use std::path::Path;

use glam::{Affine3A, Vec2};

use crate::context::{VrContext, path_to_cstring};
use crate::error::{VrError, VrResult};
use crate::input::actions::{
    ACT_GRAB, ACT_HAPTIC, ACT_POSE_HAND, ACT_RIGHT_CLICK_MOD, ACT_SCROLL_OR_DEPTH,
    ACT_TOGGLE_OVERLAY, ACT_TRIGGER, SOURCE_LEFT_HAND, SOURCE_RIGHT_HAND, get_action,
    get_action_set, get_input_source, read_analog, read_digital, read_pose,
};
use crate::input::pose::poll_device_poses;
use crate::input::{
    ACTION_SET_GLOBAL, ACTION_SET_OVERLAY_ACTIVE, ACTION_SET_OVERLAY_SCROLL,
    build_active_action_sets_scoped,
};
use crate::openvr_capi::{
    VR_INPUT_ERROR_NONE, VR_IVRInput_FnTable, VRActiveActionSet_t, VRInputValueHandle_t,
};
use domain::{ControllerSample, DeviceBattery, FrameInput, Hand, MAX_TRACKED_DEVICES};

use super::VrInputAdapter;

impl VrInputAdapter {
    /// Registers `actions.json` and resolves all action set, source, and action handles.
    pub fn new(ctx: &VrContext, manifest_path: &Path) -> VrResult<Self> {
        crate::input::validate_manifest_path(manifest_path)?;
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
            set_overlay_scroll: get_action_set(input, ACTION_SET_OVERLAY_SCROLL)?,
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
        active_hand: Option<Hand>,
        scroll_hand: Option<Hand>,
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

        let device_for = |hand: Option<Hand>| match hand {
            Some(Hand::Left) => Some(self.left_source),
            Some(Hand::Right) => Some(self.right_source),
            None => None,
        };
        let mut active_sets = build_active_action_sets_scoped(
            self.set_global,
            self.set_overlay_active,
            self.set_overlay_scroll,
            device_for(active_hand),
            device_for(scroll_hand),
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
        let hmd_pose = crate::input::resolve_hmd_pose(hmd_raw, &mut last_hmd_pose);
        self.last_hmd_pose.set(last_hmd_pose);
        let left = self.sample_hand(
            input,
            self.left_source,
            Hand::Left,
            active_hand,
            scroll_hand,
            left_raw,
        );
        let right = self.sample_hand(
            input,
            self.right_source,
            Hand::Right,
            active_hand,
            scroll_hand,
            right_raw,
        );

        Ok(FrameInput {
            now_ms,
            dt_secs,
            hmd_pose,
            left,
            right,
            batteries,
            incoming_toast: None,
        })
    }

    fn sample_hand(
        &self,
        input: &VR_IVRInput_FnTable,
        source: VRInputValueHandle_t,
        hand: Hand,
        active_hand: Option<Hand>,
        scroll_hand: Option<Hand>,
        raw_pose: Option<Affine3A>,
    ) -> ControllerSample {
        let (valid, pose) = match read_pose(input, self.pose_hand, source) {
            Some(p) => (true, p),
            None => (false, Affine3A::IDENTITY),
        };
        let is_active = active_hand == Some(hand);
        let (trigger_value, right_click_mod, grab_pressed) = if is_active {
            let trig = read_analog(input, self.trigger, source).x.clamp(0.0, 1.0);
            let rclick = read_digital(input, self.right_click_mod, source);
            let grab = read_digital(input, self.grab, source);
            (trig, rclick, grab)
        } else {
            (0.0, false, false)
        };
        let stick = if scroll_hand == Some(hand) {
            let s = read_analog(input, self.scroll_or_depth, source);
            Vec2::new(s.x, s.y)
        } else {
            Vec2::ZERO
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
