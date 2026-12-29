use glam::Vec3;

use crate::desktop_bar::{
    DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS, hit_test_desktop_bar,
    is_desktop_bar_opaque_uv,
};
use crate::math::{self, RayHit};
use crate::types::{ControllerSample, DesktopBarAction, Hand, OverlayId, WindowId};

use super::AppState;
use super::helpers::hand_idx;

impl AppState {
    pub(super) fn controller_ray_for(&self, hand: Hand, ctrl: &ControllerSample) -> (Vec3, Vec3) {
        self.filtered_rays[hand_idx(hand)].unwrap_or_else(|| math::controller_ray(ctrl.pose))
    }

    pub(super) fn raycast_overlay(
        &self,
        hand: Hand,
        ctrl: &ControllerSample,
        target: OverlayId,
    ) -> Option<RayHit> {
        if !ctrl.valid {
            return None;
        }
        let (origin, dir) = self.controller_ray_for(hand, ctrl);
        match target {
            OverlayId::Desktop(id) if self.desktop_visible => {
                let win = self.window(id)?;
                if win.locked {
                    return None;
                }
                math::ray_intersect_overlay(origin, dir, win.pose, win.size.0, win.size.1)
            }
            OverlayId::DesktopBar(id) if self.desktop_visible => {
                let win = self.window(id)?;
                let w = DESKTOP_BAR_WIDTH_METERS;
                let h = w / DESKTOP_BAR_ASPECT_RATIO;
                math::ray_intersect_overlay(origin, dir, win.bar_pose, w, h)
            }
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
        let mut best: Option<(OverlayId, RayHit)> = self
            .raycast_overlay(hand, ctrl, OverlayId::Keyboard)
            .map(|h| (OverlayId::Keyboard, h));

        if self.desktop_visible {
            for win in self.windows.iter().flatten() {
                if win.locked {
                    continue;
                }
                let target = OverlayId::Desktop(win.id);
                if let Some(hit) = self.raycast_overlay(hand, ctrl, target)
                    && best.is_none_or(|(_, prev)| hit.distance < prev.distance)
                {
                    best = Some((target, hit));
                }
            }
        }
        best
    }

    pub(super) fn raycast_desktop_bars(
        &self,
        hand: Hand,
        ctrl: &ControllerSample,
    ) -> Option<(WindowId, RayHit, DesktopBarAction)> {
        if !self.desktop_visible || !ctrl.valid {
            return None;
        }
        let (origin, dir) = self.controller_ray_for(hand, ctrl);
        let width = DESKTOP_BAR_WIDTH_METERS;
        let height = width / DESKTOP_BAR_ASPECT_RATIO;
        let monitor_count = self.monitor_layout.monitors.len();
        let mut best: Option<(WindowId, RayHit, DesktopBarAction)> = None;

        for win in self.windows.iter().flatten() {
            let Some(hit) = math::ray_intersect_overlay(origin, dir, win.bar_pose, width, height)
            else {
                continue;
            };
            let settings_open = self.is_settings_open(win.id);
            let Some(action) =
                hit_test_desktop_bar(hit.uv, win.locked, settings_open, monitor_count)
            else {
                continue;
            };
            if best.is_none_or(|(_, prev, _)| hit.distance < prev.distance) {
                best = Some((win.id, hit, action));
            }
        }
        best
    }

    /// Returns the closest desktop bar hit whose visible plate is opaque (blocks rays behind it).
    pub(super) fn raycast_desktop_bar_opaque(
        &self,
        hand: Hand,
        ctrl: &ControllerSample,
    ) -> Option<(WindowId, RayHit)> {
        if !self.desktop_visible || !ctrl.valid {
            return None;
        }
        let (origin, dir) = self.controller_ray_for(hand, ctrl);
        let width = DESKTOP_BAR_WIDTH_METERS;
        let height = width / DESKTOP_BAR_ASPECT_RATIO;
        let monitor_count = self.monitor_layout.monitors.len();
        let mut best: Option<(WindowId, RayHit)> = None;

        for win in self.windows.iter().flatten() {
            let Some(hit) = math::ray_intersect_overlay(origin, dir, win.bar_pose, width, height)
            else {
                continue;
            };
            let settings_open = !win.locked && self.is_settings_open(win.id);
            if !is_desktop_bar_opaque_uv(hit.uv, settings_open, monitor_count) {
                continue;
            }
            if best.is_none_or(|(_, prev)| hit.distance < prev.distance) {
                best = Some((win.id, hit));
            }
        }
        best
    }
}
