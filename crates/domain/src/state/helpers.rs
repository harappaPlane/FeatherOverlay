use crate::commands::{AppCommand, CommandBuffer};
use crate::config::AppConfig;
use crate::keyboard_layout::KEYBOARD_ASPECT_RATIO;
use crate::math::{self, RayHit};
use crate::types::{ControllerSample, OverlayId};

use super::AppState;

impl AppState {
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
        if (prev.display.diagonal_meters - cfg.display.diagonal_meters).abs() > 1e-5 {
            self.recompute_desktop_size();
            out.push(AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop,
                width_meters: self.desktop_size.0,
            });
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
