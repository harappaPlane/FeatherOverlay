use glam::{Affine3A, Vec3};

use crate::commands::{AppCommand, CommandBuffer};
use crate::desktop_bar::desktop_bar_relative_pose;
use crate::math;
use crate::types::OverlayId;

use super::AppState;
use super::grab_scale::{GrabScaleState, pose_usable};
use super::lifecycle::{emit_pose, emit_width};
use super::windows::size_for_monitor;
use super::wrist_satellite_emit::refresh_visible_satellite_geometry;

fn safe_dir(v: Vec3) -> Vec3 {
    if !v.is_finite() {
        return Vec3::NEG_Z;
    }
    let len_sq = v.length_squared();
    if !len_sq.is_finite() || len_sq <= 1e-8 {
        return Vec3::NEG_Z;
    }
    let unit = v / len_sq.sqrt();
    if unit.is_finite() { unit } else { Vec3::NEG_Z }
}

/// Returns the controller position in world space (Desktop/Keyboard) or
/// attached-controller local space (Wrist), or `None` for unusable poses.
pub(super) fn ctrl_pos_for_scale(
    ctrl_pose: Affine3A,
    anchor_pose: Option<Affine3A>,
) -> Option<Vec3> {
    if !pose_usable(ctrl_pose) {
        return None;
    }
    let pos = match anchor_pose {
        Some(anchor) => {
            if !pose_usable(anchor) {
                return None;
            }
            let inv = anchor.inverse();
            if !inv.is_finite() {
                return None;
            }
            inv.transform_point3(Vec3::from(ctrl_pose.translation))
        }
        None => Vec3::from(ctrl_pose.translation),
    };
    pos.is_finite().then_some(pos)
}

impl AppState {
    pub(super) fn grab_scale_push_axis(
        &self,
        target: OverlayId,
        ctrl_pose: Affine3A,
        anchor_pose: Option<Affine3A>,
        ctrl_pos: Vec3,
    ) -> Vec3 {
        let overlay_pos = match target {
            OverlayId::Desktop(id) => self
                .window(id)
                .map_or(Vec3::ZERO, |w| Vec3::from(w.pose.translation)),
            OverlayId::Keyboard => Vec3::from(self.keyboard_pose.translation),
            OverlayId::Settings => Vec3::from(self.settings.pose.translation),
            _ => {
                let w = &self.config.wrist;
                Vec3::new(w.offset_x, w.offset_y, w.offset_z)
            }
        };
        let diff = overlay_pos - ctrl_pos;
        if diff.is_finite() {
            let len_sq = diff.length_squared();
            if len_sq.is_finite() && len_sq > 1e-8 {
                let direct = diff / len_sq.sqrt();
                if direct.is_finite() {
                    return direct;
                }
            }
        }
        let forward = math::controller_ray(ctrl_pose).1;
        match anchor_pose {
            Some(anchor) if pose_usable(anchor) => {
                let inv = anchor.inverse();
                if inv.is_finite() {
                    safe_dir(inv.transform_vector3(forward))
                } else {
                    Vec3::NEG_Z
                }
            }
            _ => safe_dir(forward),
        }
    }

    pub(super) fn grab_scale_current_size(&self, target: OverlayId) -> f32 {
        match target {
            OverlayId::Desktop(id) => {
                self.window(id)
                    .map_or(self.config.display.diagonal_meters, |w| {
                        w.custom_diagonal_meters
                            .unwrap_or(self.config.display.diagonal_meters)
                    })
            }
            OverlayId::Keyboard => self.config.keyboard.width_meters,
            OverlayId::Settings => self.settings.width_meters,
            _ => self.config.wrist.width_meters,
        }
    }

    pub(super) fn apply_grab_scale_update(
        &mut self,
        target: OverlayId,
        clamped: f32,
        scale: &mut GrabScaleState,
        out: &mut CommandBuffer,
    ) {
        match target {
            OverlayId::Desktop(id) => {
                let Some(win) = self.window(id) else {
                    return;
                };
                let monitor_idx = win.monitor_idx;
                let size = size_for_monitor(&self.monitor_layout, monitor_idx, clamped);
                let Some(win) = self.window_mut(id) else {
                    return;
                };
                win.custom_diagonal_meters = Some(clamped);
                win.size = size;
                win.bar_pose = desktop_bar_relative_pose(win.pose, size.1);
                let bar_pose = win.bar_pose;
                emit_width(OverlayId::Desktop(id), size.0, out);
                emit_pose(OverlayId::DesktopBar(id), bar_pose, out);
                if self.focused_window == Some(id) {
                    self.sync_keyboard_pose(out);
                }
            }
            OverlayId::Keyboard => {
                self.config.keyboard.width_meters = clamped;
                let width = self.effective_keyboard_width();
                out.push(AppCommand::SetOverlayWidth {
                    target: OverlayId::Keyboard,
                    width_meters: width,
                });
                scale.dirty = true;
            }
            OverlayId::Wrist => {
                self.config.wrist.width_meters = clamped;
                self.wrist.last_width_meters = Some(clamped);
                out.push(AppCommand::SetOverlayWidth {
                    target: OverlayId::Wrist,
                    width_meters: clamped,
                });
                refresh_visible_satellite_geometry(self, out);
                scale.dirty = true;
            }
            OverlayId::Settings => {
                self.settings.width_meters = clamped;
                emit_width(OverlayId::Settings, clamped, out);
            }
            _ => {}
        }
    }
}
