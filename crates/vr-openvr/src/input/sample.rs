use glam::{Affine3A, Vec2};

use crate::input::HandActionHandles;
use crate::input::actions::{
    read_analog, read_analog_state, read_digital, read_digital_state, read_pose,
};
use crate::openvr_capi::{VR_IVRInput_FnTable, VRInputValueHandle_t};
use domain::{ControllerSample, Hand};

use super::adapter::PollInputScope;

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
