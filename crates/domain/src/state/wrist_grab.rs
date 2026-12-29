use glam::{EulerRot, Quat, Vec3};

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::types::{ControllerSample, FrameInput, Hand, HapticKind, OverlayId};
use crate::wrist;

use super::grab::{GrabAnchor, begin_grab, step_grab};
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
    let mut grab_cfg = state.config.input;
    grab_cfg.grab_min_distance = WRIST_GRAB_MIN_DIST;
    grab_cfg.grab_max_distance = WRIST_GRAB_MAX_DIST;
    let a = begin_grab(opp.pose, wrist_world, OverlayId::Wrist, &grab_cfg);
    state.mode = InteractionMode::Grabbing {
        hand: opp_hand,
        target: OverlayId::Wrist,
        local_dir: a.local_dir,
        local_rot: a.local_rot,
        current_dist: a.current_dist,
        smoothed_pose: a.smoothed_pose,
    };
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
        state.mode = if state.is_desktop_visible() {
            InteractionMode::Idle
        } else {
            InteractionMode::Hidden
        };
        return;
    }
    if !ctrl.pose.is_finite() || ctrl.pose.matrix3.determinant().abs() < 1e-6 {
        return;
    }
    let mut grab_cfg = state.config.input;
    grab_cfg.grab_min_distance = WRIST_GRAB_MIN_DIST;
    grab_cfg.grab_max_distance = WRIST_GRAB_MAX_DIST;
    let new_world_pose = step_grab(&mut anchor, &ctrl, input.dt_secs, &grab_cfg);
    state.mode = InteractionMode::Grabbing {
        hand,
        target: OverlayId::Wrist,
        local_dir: anchor.local_dir,
        local_rot: anchor.local_rot,
        current_dist: anchor.current_dist,
        smoothed_pose: anchor.smoothed_pose,
    };
    let anchor_pose = attached.wrist_anchor_pose();
    if !anchor_pose.is_finite() || anchor_pose.matrix3.determinant().abs() < 1e-6 {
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
