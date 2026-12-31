use glam::{Affine3A, Vec3};

use crate::commands::{CommandBuffer, emit_haptic};
use crate::settings::{
    SETTINGS_DEFAULT_WIDTH_METERS, SETTINGS_MAX_WIDTH_METERS, SETTINGS_MIN_WIDTH_METERS,
};
use crate::types::{ControllerSample, Hand, HapticKind, OverlayId};

use super::AppState;
use super::grab_scale_apply::ctrl_pos_for_scale;

/// Active trigger push/pull scaling state while grabbing an overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrabScaleState {
    pub start_ctrl_pos: Vec3,
    pub push_axis: Vec3,
    pub start_size: f32,
    pub clamped_edge: i8,
    pub dirty: bool,
}

pub(super) const fn scale_bounds(target: OverlayId) -> (f32, f32) {
    match target {
        OverlayId::Desktop(_) => (0.2, 10.0),
        OverlayId::Keyboard => (0.2, 3.0),
        OverlayId::Settings => (SETTINGS_MIN_WIDTH_METERS, SETTINGS_MAX_WIDTH_METERS),
        _ => (0.05, 0.40),
    }
}

pub(super) fn pose_usable(pose: Affine3A) -> bool {
    pose.is_finite() && pose.matrix3.determinant().abs() >= 1e-6
}

fn finite_clamp(v: f32, min: f32, max: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        default
    }
}

fn edge_state(size: f32, min_s: f32, max_s: f32) -> i8 {
    if size <= min_s + 1e-6 {
        -1
    } else if size >= max_s - 1e-6 {
        1
    } else {
        0
    }
}

impl AppState {
    fn grab_scale_start_size(&self, target: OverlayId) -> f32 {
        match target {
            OverlayId::Desktop(id) => {
                let diag = self
                    .window(id)
                    .and_then(|w| w.custom_diagonal_meters)
                    .unwrap_or(self.config.display.diagonal_meters);
                finite_clamp(diag, 0.2, 10.0, 1.38)
            }
            OverlayId::Keyboard => finite_clamp(self.config.keyboard.width_meters, 0.2, 3.0, 0.8),
            OverlayId::Settings => finite_clamp(
                self.settings.width_meters,
                SETTINGS_MIN_WIDTH_METERS,
                SETTINGS_MAX_WIDTH_METERS,
                SETTINGS_DEFAULT_WIDTH_METERS,
            ),
            _ => finite_clamp(self.config.wrist.width_meters, 0.05, 0.40, 0.12),
        }
    }

    pub(super) fn begin_grab_scale(
        &mut self,
        hand: Hand,
        target: OverlayId,
        ctrl: &ControllerSample,
        anchor_pose: Option<Affine3A>,
        out: &mut CommandBuffer,
    ) -> Option<GrabScaleState> {
        let start_ctrl_pos = ctrl_pos_for_scale(ctrl.pose, anchor_pose)?;
        let push_axis = self.grab_scale_push_axis(target, ctrl.pose, anchor_pose, start_ctrl_pos);
        if !push_axis.is_finite() || push_axis.length_squared() <= 1e-8 {
            return None;
        }
        let start_size = self.grab_scale_start_size(target);
        let (min_s, max_s) = scale_bounds(target);
        let clamped_edge = edge_state(start_size, min_s, max_s);
        emit_haptic(self, hand, HapticKind::ButtonConfirm, out);
        Some(GrabScaleState {
            start_ctrl_pos,
            push_axis,
            start_size,
            clamped_edge,
            dirty: false,
        })
    }

    pub(super) fn step_grab_scale_active(
        &mut self,
        hand: Hand,
        target: OverlayId,
        ctrl: &ControllerSample,
        anchor_pose: Option<Affine3A>,
        mut scale: GrabScaleState,
        out: &mut CommandBuffer,
    ) -> GrabScaleState {
        let Some(cur_pos) = ctrl_pos_for_scale(ctrl.pose, anchor_pose) else {
            return scale;
        };
        let delta_m = (cur_pos - scale.start_ctrl_pos).dot(scale.push_axis);
        if !delta_m.is_finite() {
            return scale;
        }
        let speed = if self.config.input.grab_scale_speed.is_finite() {
            self.config.input.grab_scale_speed.clamp(0.5, 5.0)
        } else {
            2.0
        };
        let raw = scale.start_size * (speed * delta_m).clamp(-10.0, 10.0).exp();
        if !raw.is_finite() {
            return scale;
        }
        let (min_s, max_s) = scale_bounds(target);
        let clamped = raw.clamp(min_s, max_s);
        let edge = edge_state(clamped, min_s, max_s);
        if edge != 0 && edge != scale.clamped_edge {
            emit_haptic(self, hand, HapticKind::HoverTick, out);
        }
        scale.clamped_edge = edge;
        let prev_size = self.grab_scale_current_size(target);
        if !prev_size.is_finite() || (clamped - prev_size).abs() > 1e-5 {
            self.apply_grab_scale_update(target, clamped, &mut scale, out);
        }
        scale
    }
}
