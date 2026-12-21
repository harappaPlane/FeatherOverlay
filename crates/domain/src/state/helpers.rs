use glam::{Affine3A, Quat, Vec3};

use crate::config::InputConfig;
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::math::{self, RayHit};
use crate::monitor::MonitorLayout;
use crate::types::{ControllerSample, FrameInput, Hand, OverlayId};

use super::AppState;
use super::grab::GrabAnchor;

pub(super) const fn hand_idx(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

pub(super) fn normalized_quat(q: Quat) -> Quat {
    if q.is_finite() && q.length_squared() > 1e-8 {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

pub(super) fn safe_grab_bounds(cfg: &InputConfig) -> (f32, f32) {
    let a = if cfg.grab_min_distance.is_finite() && cfg.grab_min_distance > 0.0 {
        cfg.grab_min_distance
    } else {
        0.3
    };
    let b = if cfg.grab_max_distance.is_finite() && cfg.grab_max_distance > 0.0 {
        cfg.grab_max_distance
    } else {
        5.0
    };
    (a.min(b), a.max(b))
}

pub(super) fn smooth_grab_pose(
    anchor: &mut GrabAnchor,
    target_pose: Affine3A,
    dt_secs: f32,
    cfg: &InputConfig,
) -> Affine3A {
    let s = if cfg.grab_smoothing.is_finite() {
        cfg.grab_smoothing.clamp(0.0, 0.95)
    } else {
        0.0
    };
    if s <= 1e-5 || !dt_secs.is_finite() || !anchor.smoothed_pose.is_finite() {
        anchor.smoothed_pose = target_pose;
        return target_pose;
    }
    if dt_secs <= 0.0 {
        return anchor.smoothed_pose;
    }
    let alpha = (1.0 - s.powf(dt_secs * 90.0)).clamp(0.0, 1.0);
    let prev_pos = Vec3::from(anchor.smoothed_pose.translation);
    let target_pos = Vec3::from(target_pose.translation);
    let prev_rot = normalized_quat(Quat::from_affine3(&anchor.smoothed_pose));
    let target_rot = normalized_quat(Quat::from_affine3(&target_pose));
    let target_rot = if prev_rot.dot(target_rot) < 0.0 {
        -target_rot
    } else {
        target_rot
    };
    let next_pos = prev_pos.lerp(target_pos, alpha);
    let next_rot = prev_rot.slerp(target_rot, alpha).normalize();
    let smoothed = Affine3A::from_rotation_translation(next_rot, next_pos);
    if smoothed.is_finite() {
        anchor.smoothed_pose = smoothed;
        smoothed
    } else {
        anchor.smoothed_pose = target_pose;
        target_pose
    }
}

fn next_trigger_down(prev: bool, ctrl: &ControllerSample, ic: &InputConfig) -> bool {
    if !ctrl.valid
        || !ctrl.trigger_value.is_finite()
        || ctrl.trigger_value <= ic.trigger_release_threshold
    {
        false
    } else if ctrl.trigger_value >= ic.trigger_press_threshold {
        true
    } else {
        prev
    }
}

impl AppState {
    pub(super) fn compute_trigger_edges(&self, input: &FrameInput) -> ([bool; 2], [bool; 2]) {
        let ic = &self.config.input;
        let p = self.prev_trigger_down;
        let cur = [
            next_trigger_down(p[0], &input.left, ic),
            next_trigger_down(p[1], &input.right, ic),
        ];
        (cur, [!p[0] && cur[0], !p[1] && cur[1]])
    }

    /// Updates the OS monitor layout (e.g. after monitor connect/disconnect) and clamps index.
    pub fn set_monitor_layout(&mut self, layout: MonitorLayout) {
        let idx = self.current_monitor_idx;
        self.set_monitor_layout_and_select(layout, idx);
    }

    /// Updates the OS monitor layout and selects `next_idx` (clamping out-of-range to `0`).
    pub fn set_monitor_layout_and_select(&mut self, layout: MonitorLayout, next_idx: usize) {
        self.monitor_layout = layout;
        self.select_monitor(next_idx);
    }

    /// Selects a monitor by index (clamping out-of-range to `0`) and marks overlay size dirty if changed.
    pub fn select_monitor(&mut self, index: usize) {
        self.current_monitor_idx = if self.monitor_layout.monitors.is_empty()
            || index >= self.monitor_layout.monitors.len()
        {
            0
        } else {
            index
        };
        let prev_size = self.desktop_size;
        self.recompute_desktop_size();
        self.pointer.reset_hover();
        if (self.desktop_size.0 - prev_size.0).abs() > 1e-5
            || (self.desktop_size.1 - prev_size.1).abs() > 1e-5
        {
            self.desktop_width_dirty = true;
        }
        self.desktop_bar_pose = desktop_bar_relative_pose(self.desktop_pose, self.desktop_size.1);
        self.desktop_bar.dirty = true;
        self.wrist.dirty = true;
    }

    pub(super) fn controller_ray_for(&self, hand: Hand, ctrl: &ControllerSample) -> (Vec3, Vec3) {
        self.filtered_rays[hand_idx(hand)].unwrap_or_else(|| math::controller_ray(ctrl.pose))
    }

    pub(super) fn raycast_overlay(
        &self,
        hand: Hand,
        ctrl: &ControllerSample,
        target: OverlayId,
    ) -> Option<RayHit> {
        if !ctrl.valid || self.desktop_bar.locked {
            return None;
        }
        let (origin, dir) = self.controller_ray_for(hand, ctrl);
        match target {
            OverlayId::Desktop if self.desktop_visible => math::ray_intersect_overlay(
                origin,
                dir,
                self.desktop_pose,
                self.desktop_size.0,
                self.desktop_size.1,
            ),
            OverlayId::Keyboard if self.keyboard_visible => {
                let spec = self.keyboard_spec();
                let w = spec.effective_width_meters(self.config.keyboard.width_meters);
                math::ray_intersect_overlay(
                    origin,
                    dir,
                    self.keyboard_pose,
                    w,
                    w / spec.aspect_ratio(),
                )
            }
            _ => None,
        }
    }

    pub(super) fn raycast_best(
        &self,
        hand: Hand,
        ctrl: &ControllerSample,
    ) -> Option<(OverlayId, RayHit)> {
        let kb = self
            .raycast_overlay(hand, ctrl, OverlayId::Keyboard)
            .map(|h| (OverlayId::Keyboard, h));
        let dt = self
            .raycast_overlay(hand, ctrl, OverlayId::Desktop)
            .map(|h| (OverlayId::Desktop, h));
        match (kb, dt) {
            (Some(k), Some(d)) => Some(if k.1.distance <= d.1.distance { k } else { d }),
            (Some(k), None) => Some(k),
            (None, Some(d)) => Some(d),
            (None, None) => None,
        }
    }
}
