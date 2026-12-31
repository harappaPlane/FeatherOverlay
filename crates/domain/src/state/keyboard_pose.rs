use glam::Affine3A;

use crate::commands::CommandBuffer;
use crate::keyboard_layout::{KeyboardLayout, LayoutSpec};
use crate::math;
use crate::types::OverlayId;

use super::AppState;
use super::emit::emit_pose;

impl AppState {
    pub(super) fn keyboard_spec(&self) -> LayoutSpec {
        LayoutSpec::for_preset(self.config.keyboard.layout, self.config.keyboard.size)
    }

    pub(super) fn keyboard_layout(&self) -> KeyboardLayout {
        KeyboardLayout::for_preset(self.config.keyboard.layout, self.config.keyboard.size)
    }

    pub(super) fn effective_keyboard_width(&self) -> f32 {
        self.keyboard_spec()
            .effective_width_meters(self.config.keyboard.width_meters)
    }

    pub(super) fn keyboard_anchor_window(&self) -> Option<(Affine3A, f32)> {
        let id = self
            .focused_window
            .filter(|&wid| self.window(wid).is_some())
            .or_else(|| self.first_window_id())?;
        let win = self.window(id)?;
        Some((win.pose, win.size.1))
    }

    pub(super) fn compute_keyboard_pose(&self) -> Affine3A {
        let spec = self.keyboard_spec();
        let width_m = spec.effective_width_meters(self.config.keyboard.width_meters);
        let (anchor_pose, anchor_h) = self
            .keyboard_anchor_window()
            .unwrap_or((Affine3A::IDENTITY, 0.7));
        math::keyboard_relative_pose_for_aspect(
            anchor_pose,
            anchor_h,
            width_m,
            spec.aspect_ratio(),
            self.config.keyboard.tilt_degrees,
        )
    }

    pub(super) fn sync_keyboard_pose(&mut self, out: &mut CommandBuffer) {
        self.keyboard_pose = self.compute_keyboard_pose();
        if self.keyboard_visible {
            emit_pose(OverlayId::Keyboard, self.keyboard_pose, out);
        }
    }
}
