use crate::config::InputConfig;
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::keyboard_layout::KEYBOARD_ASPECT_RATIO;
use crate::math::{self, RayHit};
use crate::monitor::MonitorLayout;
use crate::types::{ControllerSample, FrameInput, Hand, OverlayId};

use super::AppState;

pub(super) const fn hand_idx(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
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
    }

    pub(super) fn raycast_overlay(
        &self,
        ctrl: &ControllerSample,
        target: OverlayId,
    ) -> Option<RayHit> {
        if !ctrl.valid || self.desktop_bar.locked {
            return None;
        }
        let (origin, dir) = math::controller_ray(ctrl.pose);
        match target {
            OverlayId::Desktop if self.desktop_visible => math::ray_intersect_overlay(
                origin,
                dir,
                self.desktop_pose,
                self.desktop_size.0,
                self.desktop_size.1,
            ),
            OverlayId::Keyboard if self.keyboard_visible => {
                let w = self.config.keyboard.width_meters;
                math::ray_intersect_overlay(
                    origin,
                    dir,
                    self.keyboard_pose,
                    w,
                    w / KEYBOARD_ASPECT_RATIO,
                )
            }
            _ => None,
        }
    }

    pub(super) fn raycast_best(&self, ctrl: &ControllerSample) -> Option<(OverlayId, RayHit)> {
        let kb = self
            .raycast_overlay(ctrl, OverlayId::Keyboard)
            .map(|h| (OverlayId::Keyboard, h));
        let dt = self
            .raycast_overlay(ctrl, OverlayId::Desktop)
            .map(|h| (OverlayId::Desktop, h));
        match (kb, dt) {
            (Some(k), Some(d)) => Some(if k.1.distance <= d.1.distance { k } else { d }),
            (Some(k), None) => Some(k),
            (None, Some(d)) => Some(d),
            (None, None) => None,
        }
    }
}
