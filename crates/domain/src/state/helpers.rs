use crate::commands::{AppCommand, CommandBuffer};
use crate::config::{AppConfig, InputConfig};
use crate::keyboard_layout::KEYBOARD_ASPECT_RATIO;
use crate::math::{self, RayHit};
use crate::monitor::MonitorLayout;
use crate::types::{ControllerSample, DEFAULT_OVERLAY_DISTANCE, FrameInput, Hand, OverlayId};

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
    }

    pub(super) fn ensure_desktop_placed_and_sized(
        &mut self,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) {
        if !self.has_placed_desktop {
            self.has_placed_desktop = true;
            self.desktop_width_dirty = false;
            self.desktop_pose = math::hmd_front_pose(input.hmd_pose, DEFAULT_OVERLAY_DISTANCE);
            self.keyboard_pose = self.compute_keyboard_pose();
            out.push(AppCommand::SetOverlayTransform {
                target: OverlayId::Desktop,
                transform: self.desktop_pose,
            });
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
            out.push(AppCommand::SetOverlayAlpha {
                target: OverlayId::Desktop,
                alpha: self.config.display.opacity,
            });
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::Desktop,
                visible: self.desktop_visible,
            });
        } else if self.desktop_width_dirty {
            self.desktop_width_dirty = false;
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
            self.sync_keyboard_pose(out);
        }
    }

    pub(super) fn raycast_overlay(
        &self,
        ctrl: &ControllerSample,
        target: OverlayId,
    ) -> Option<RayHit> {
        if !ctrl.valid {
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

    pub(super) fn sync_external_config(&mut self, cfg: &AppConfig, out: &mut CommandBuffer) {
        if *cfg == self.last_external_config {
            return;
        }
        self.last_external_config = *cfg;
        if *cfg == self.config {
            return;
        }
        let prev = self.config;
        self.config = *cfg;
        if prev.keyboard.layout != cfg.keyboard.layout {
            self.keyboard.release_all(prev.keyboard.layout, out);
            out.push(AppCommand::SetKeyboardLayout(cfg.keyboard.layout));
        }
        let mut keyboard_pose_dirty = false;
        if (prev.display.diagonal_meters - cfg.display.diagonal_meters).abs() > 1e-5 {
            self.recompute_desktop_size();
            self.desktop_width_dirty = false;
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
            keyboard_pose_dirty = true;
        }
        if (prev.keyboard.width_meters - cfg.keyboard.width_meters).abs() > 1e-5
            && self.keyboard_visible
        {
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Keyboard,
                width_meters: cfg.keyboard.width_meters,
            });
        }
        if (prev.keyboard.tilt_degrees - cfg.keyboard.tilt_degrees).abs() > 1e-5 {
            keyboard_pose_dirty = true;
        }
        if keyboard_pose_dirty {
            self.sync_keyboard_pose(out);
        }
        if (prev.display.opacity - cfg.display.opacity).abs() > 1e-5 {
            out.push(AppCommand::SetOverlayAlpha {
                target: OverlayId::Desktop,
                alpha: cfg.display.opacity,
            });
        }
        self.wrist.dirty = true;
    }
}
