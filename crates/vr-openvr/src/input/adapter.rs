use std::cell::Cell;
use std::path::Path;

use glam::{Affine3A, Vec2};

use crate::context::{VrContext, path_to_cstring};
use crate::error::{VrError, VrResult};
use crate::input::actions::{
    ACT_GRAB, ACT_GRAB_DEPTH, ACT_HAPTIC, ACT_POSE_HAND, ACT_RIGHT_CLICK_MOD, ACT_SCROLL,
    ACT_TOGGLE_OVERLAY, ACT_TRIGGER, SOURCE_LEFT_HAND, SOURCE_RIGHT_HAND, get_action,
    get_action_set, get_input_source, read_analog, read_analog_state, read_digital,
    read_digital_state, read_pose,
};
use crate::input::pose::{poll_device_poses_with_indices, query_controller_indices};
use crate::input::{
    ACTION_SET_GLOBAL, ACTION_SET_OVERLAY_ACTIVE, ACTION_SET_OVERLAY_GRAB_DEPTH,
    ACTION_SET_OVERLAY_SCROLL, HandActionHandles, ScopedActionSetDevices, ScopedActionSetHandles,
    build_active_action_sets_scoped,
};
use crate::openvr_capi::{
    INVALID_INPUT_VALUE_HANDLE, K_UN_TRACKED_DEVICE_INDEX_INVALID, VR_INPUT_ERROR_NONE,
    VR_IVRInput_FnTable, VRActiveActionSet_t, VRInputValueHandle_t,
};
use domain::{ControllerSample, DeviceBattery, FrameInput, Hand, MAX_TRACKED_DEVICES};

use super::VrInputAdapter;

const CONTROLLER_ROLE_REFRESH_MS: u64 = 500;

/// Per-tick hand scoping and SteamVR input-suppression policy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PollInputScope {
    pub active_hand: Option<Hand>,
    pub scroll_hand: Option<Hand>,
    pub grab_depth_hand: Option<Hand>,
    pub block_vr_input: bool,
}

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
            set_overlay_grab_depth: get_action_set(input, ACTION_SET_OVERLAY_GRAB_DEPTH)?,
            left_source: get_input_source(input, SOURCE_LEFT_HAND)?,
            right_source: get_input_source(input, SOURCE_RIGHT_HAND)?,
            pose_hand: get_action(input, ACT_POSE_HAND)?,
            toggle_overlay: get_action(input, ACT_TOGGLE_OVERLAY)?,
            trigger: get_action(input, ACT_TRIGGER)?,
            grab: get_action(input, ACT_GRAB)?,
            right_click_mod: get_action(input, ACT_RIGHT_CLICK_MOD)?,
            scroll: get_action(input, ACT_SCROLL)?,
            grab_depth: get_action(input, ACT_GRAB_DEPTH)?,
            haptic: get_action(input, ACT_HAPTIC)?,
            last_hmd_pose: Cell::new(Affine3A::IDENTITY),
            cached_controller_indices: Cell::new((
                K_UN_TRACKED_DEVICE_INDEX_INVALID,
                K_UN_TRACKED_DEVICE_INDEX_INVALID,
            )),
            last_role_refresh_ms: Cell::new(None),
        })
    }

    /// Updates OpenVR action sets and builds a per-tick [`FrameInput`] snapshot.
    pub fn poll_frame_input(
        &self,
        ctx: &VrContext,
        now_ms: u64,
        dt_secs: f32,
        scope: PollInputScope,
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
        let handles = ScopedActionSetHandles {
            global: self.set_global,
            overlay_active: self.set_overlay_active,
            overlay_scroll: self.set_overlay_scroll,
            overlay_grab_depth: self.set_overlay_grab_depth,
        };
        let passive = match scope.active_hand {
            Some(h) => device_for(Some(h.other())),
            None => Some(INVALID_INPUT_VALUE_HANDLE),
        };
        let devices = ScopedActionSetDevices {
            active: device_for(scope.active_hand),
            passive,
            scroll: device_for(scope.scroll_hand),
            grab_depth: device_for(scope.grab_depth_hand),
            block_vr_input: scope.block_vr_input,
        };
        let mut active_sets = build_active_action_sets_scoped(handles, devices);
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

        if self
            .last_role_refresh_ms
            .get()
            .is_none_or(|last| now_ms.saturating_sub(last) >= CONTROLLER_ROLE_REFRESH_MS)
        {
            self.cached_controller_indices
                .set(query_controller_indices(ctx));
            self.last_role_refresh_ms.set(Some(now_ms));
        }
        let (left_idx, right_idx) = self.cached_controller_indices.get();
        let (hmd_raw, left_raw, right_raw) =
            poll_device_poses_with_indices(ctx, left_idx, right_idx);
        let mut last_hmd_pose = self.last_hmd_pose.get();
        let hmd_pose = crate::input::resolve_hmd_pose(hmd_raw, &mut last_hmd_pose);
        self.last_hmd_pose.set(last_hmd_pose);
        let left = self.sample_hand(input, self.left_source, Hand::Left, scope, left_raw);
        let right = self.sample_hand(input, self.right_source, Hand::Right, scope, right_raw);

        Ok(FrameInput {
            now_ms,
            dt_secs,
            hmd_pose,
            left,
            right,
            batteries,
            incoming_toast: None,
            removed_os_toast_id: None,
            media: domain::MediaTickState::default(),
            keyboard_locks: domain::KeyboardLockStates::default(),
        })
    }

    fn sample_hand(
        &self,
        input: &VR_IVRInput_FnTable,
        source: VRInputValueHandle_t,
        hand: Hand,
        scope: PollInputScope,
        raw_pose: Option<Affine3A>,
    ) -> ControllerSample {
        let handles = HandActionHandles {
            pose_hand: self.pose_hand,
            trigger: self.trigger,
            right_click_mod: self.right_click_mod,
            grab: self.grab,
            scroll: self.scroll,
            grab_depth: self.grab_depth,
            toggle_overlay: self.toggle_overlay,
        };
        sample_hand_from_table(input, handles, source, hand, scope, raw_pose)
    }
}

/// Samples a single hand's controller state directly from a raw `IVRInput` function table.
pub fn sample_hand_from_table(
    input: &VR_IVRInput_FnTable,
    handles: HandActionHandles,
    source: VRInputValueHandle_t,
    hand: Hand,
    scope: PollInputScope,
    raw_pose: Option<Affine3A>,
) -> ControllerSample {
    let Some(pose) = read_pose(input, handles.pose_hand, source) else {
        return ControllerSample {
            valid: false,
            actions_sampled: false,
            raw_pose,
            ..ControllerSample::default()
        };
    };
    let (trig_active, trig_data) = read_analog_state(input, handles.trigger, source);
    let trigger_value = trig_data.x.clamp(0.0, 1.0);
    let right_click_mod = if trigger_value > 0.0 {
        read_digital(input, handles.right_click_mod, source)
    } else {
        false
    };
    let (grab_active, grab_pressed) = read_digital_state(input, handles.grab, source);
    let actions_sampled = trig_active || grab_active;
    let stick = if scope.grab_depth_hand == Some(hand) {
        let s = read_analog(input, handles.grab_depth, source);
        Vec2::new(s.x, s.y)
    } else if scope.scroll_hand == Some(hand) {
        let s = read_analog(input, handles.scroll, source);
        Vec2::new(s.x, s.y)
    } else {
        Vec2::ZERO
    };
    ControllerSample {
        valid: true,
        pose,
        raw_pose,
        trigger_value,
        right_click_mod,
        grab_pressed,
        actions_sampled,
        stick,
        toggle_overlay: read_digital(input, handles.toggle_overlay, source),
        toggle_keyboard: false,
        switch_monitor: false,
        reset_overlay_pose: false,
    }
}
