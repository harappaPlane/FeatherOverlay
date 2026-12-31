use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyboardLayout, LayoutSpec};
use crate::math;
use crate::types::{ControllerSample, FrameInput, Hand, OverlayId};

use super::AppState;

pub(super) fn emit_vis(target: OverlayId, visible: bool, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayVisible { target, visible });
}

pub(super) fn emit_pose(target: OverlayId, transform: Affine3A, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayTransform { target, transform });
}

pub(super) fn emit_width(target: OverlayId, width_meters: f32, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayWidth {
        target,
        width_meters,
    });
}

impl AppState {
    pub(super) fn controller<'a>(&self, input: &'a FrameInput, hand: Hand) -> &'a ControllerSample {
        match hand {
            Hand::Left => &input.left,
            Hand::Right => &input.right,
        }
    }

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

    pub(super) fn handle_global_edges(&mut self, input: &FrameInput, out: &mut CommandBuffer) {
        let [toggle_desktop, toggle_kb, cycle_monitor, reset_pose] =
            self.hands.global_rising_edges(input);
        if toggle_desktop {
            self.toggle_desktop(input.hmd_pose, out);
        }
        if toggle_kb && (self.keyboard_visible || self.is_desktop_visible()) {
            self.set_keyboard_visible(!self.keyboard_visible, out);
        }
        if cycle_monitor {
            self.cycle_focused_monitor(out);
        }
        if reset_pose {
            self.reset_pose(input.hmd_pose, out);
        }
    }
}
