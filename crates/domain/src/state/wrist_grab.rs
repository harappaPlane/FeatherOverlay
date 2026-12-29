use glam::{EulerRot, Quat, Vec3};

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::config::InputConfig;
use crate::types::{ControllerSample, FrameInput, Hand, HapticKind, OverlayId};
use crate::wrist;

use super::grab::{GrabAnchor, begin_grab, step_grab};
use super::grab_scale::{GrabScaleState, pose_usable};
use super::helpers::hand_idx;
use super::wrist_step::hand_role;
use super::{AppState, InteractionMode};

const WRIST_GRAB_MIN_DIST: f32 = 0.05;
const WRIST_GRAB_MAX_DIST: f32 = 1.2;

fn clamp_finite(v: f32, min: f32, max: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        0.0
    }
}

fn wrist_grab_cfg(state: &AppState) -> InputConfig {
    let mut cfg = state.config.input;
    cfg.grab_min_distance = WRIST_GRAB_MIN_DIST;
    cfg.grab_max_distance = WRIST_GRAB_MAX_DIST;
    cfg
}

fn set_wrist_grabbing(
    state: &mut AppState,
    hand: Hand,
    anchor: &GrabAnchor,
    scale: Option<GrabScaleState>,
) {
    state.mode = InteractionMode::Grabbing {
        hand,
        target: OverlayId::Wrist,
        local_dir: anchor.local_dir,
        local_rot: anchor.local_rot,
        current_dist: anchor.current_dist,
        smoothed_pose: anchor.smoothed_pose,
        scale,
    };
}

pub(super) fn start_wrist_grab(
    state: &mut AppState,
    opp_hand: Hand,
    opp: &ControllerSample,
    input: &FrameInput,
    out: &mut CommandBuffer,
) {
    let wrist_hand = state.config.wrist.hand;
    let attached = *state.controller(input, wrist_hand);
    let wrist_world =
        wrist::wrist_world_transform(attached.wrist_anchor_pose(), &state.config.wrist);
    let a = begin_grab(
        opp.pose,
        wrist_world,
        OverlayId::Wrist,
        &wrist_grab_cfg(state),
    );
    state.grab_scale_rearm = opp.trigger_value.is_finite()
        && opp.trigger_value > state.config.input.trigger_release_threshold;
    set_wrist_grabbing(state, opp_hand, &a, None);
    state
        .keyboard
        .release_held_keys_and_hover(state.config.keyboard.layout, out);
    super::wrist_satellite_interact::clear_all_wrist_hover(state);
    state.wrist.dirty = true;
    emit_haptic(state, opp_hand, HapticKind::ButtonConfirm, out);
}

pub(super) fn step_active_wrist_grab(
    state: &mut AppState,
    input: &FrameInput,
    hand: Hand,
    mut anchor: GrabAnchor,
    scale: Option<GrabScaleState>,
    cur_trigger_down: [bool; 2],
    out: &mut CommandBuffer,
) {
    let ctrl = *state.controller(input, hand);
    let wrist_hand = state.config.wrist.hand;
    let attached = *state.controller(input, wrist_hand);
    if !ctrl.valid
        || !ctrl.actions_sampled
        || !ctrl.grab_pressed
        || !attached.valid
        || !state.config.wrist.enabled
    {
        out.push(AppCommand::SaveConfigAsync);
        state.grab_scale_rearm = false;
        state.mode = if state.is_desktop_visible() {
            InteractionMode::Idle
        } else {
            InteractionMode::Hidden
        };
        return;
    }
    let anchor_pose = attached.wrist_anchor_pose();
    let trigger_down = cur_trigger_down[hand_idx(hand)];
    if state.grab_scale_rearm && !trigger_down {
        state.grab_scale_rearm = false;
    }
    let effective_trigger = trigger_down && !state.grab_scale_rearm;
    if let Some(s) = scale {
        if effective_trigger {
            let updated = state.step_grab_scale_active(
                hand,
                OverlayId::Wrist,
                &ctrl,
                Some(anchor_pose),
                s,
                out,
            );
            set_wrist_grabbing(state, hand, &anchor, Some(updated));
            return;
        }
        if s.dirty {
            out.push(AppCommand::SaveConfigAsync);
        }
        if pose_usable(ctrl.pose) && pose_usable(anchor_pose) {
            let wrist_world = wrist::wrist_world_transform(anchor_pose, &state.config.wrist);
            anchor = begin_grab(
                ctrl.pose,
                wrist_world,
                OverlayId::Wrist,
                &wrist_grab_cfg(state),
            );
        }
        set_wrist_grabbing(state, hand, &anchor, None);
        return;
    }
    if effective_trigger {
        if let Some(new_scale) =
            state.begin_grab_scale(hand, OverlayId::Wrist, &ctrl, Some(anchor_pose), out)
        {
            set_wrist_grabbing(state, hand, &anchor, Some(new_scale));
        }
        return;
    }
    if !pose_usable(ctrl.pose) {
        return;
    }
    let new_world_pose = step_grab(&mut anchor, &ctrl, input.dt_secs, &wrist_grab_cfg(state));
    set_wrist_grabbing(state, hand, &anchor, None);
    if !pose_usable(anchor_pose) {
        return;
    }
    let rel = anchor_pose.inverse() * new_world_pose;
    if !rel.is_finite() {
        return;
    }
    let offset = Vec3::from(rel.translation);
    let q = Quat::from_affine3(&rel);
    let q = if q.is_finite() && q.length_squared() > 1e-8 {
        q.normalize()
    } else {
        Quat::IDENTITY
    };
    let (rot_y, rot_x, rot_z) = q.to_euler(EulerRot::YXZ);
    let w = &mut state.config.wrist;
    w.offset_x = clamp_finite(offset.x, -1.0, 1.0);
    w.offset_y = clamp_finite(offset.y, -1.0, 1.0);
    w.offset_z = clamp_finite(offset.z, -1.0, 1.0);
    w.rotation_x_deg = clamp_finite(rot_x.to_degrees(), -180.0, 180.0);
    w.rotation_y_deg = clamp_finite(rot_y.to_degrees(), -180.0, 180.0);
    w.rotation_z_deg = clamp_finite(rot_z.to_degrees(), -180.0, 180.0);
    let clamped_rel = wrist::wrist_relative_transform(w);
    state.wrist.last_rel_transform = Some(clamped_rel);
    out.push(AppCommand::SetOverlayTransformTrackedDevice {
        target: OverlayId::Wrist,
        role: hand_role(wrist_hand),
        transform: clamped_rel,
    });
    super::wrist_satellite_emit::emit_visible_satellite_transforms(
        state,
        wrist_hand,
        clamped_rel,
        out,
    );
}
