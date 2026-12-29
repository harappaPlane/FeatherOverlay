use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyboardLayout, LayoutSpec};
use crate::math;
use crate::types::{ControllerSample, FrameInput, Hand, LaserVisual, OverlayId};

use super::{AppState, InteractionMode};

pub(super) const fn edges_of(c: &ControllerSample) -> [bool; 5] {
    if !c.valid {
        return [false; 5];
    }
    [
        c.grab_pressed && c.actions_sampled,
        c.toggle_overlay,
        c.toggle_keyboard,
        c.switch_monitor,
        c.reset_overlay_pose,
    ]
}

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
    /// Returns the hand currently driving a high-priority interaction, if any.
    #[must_use]
    pub const fn high_priority_hand(&self) -> Option<Hand> {
        match self.mode {
            InteractionMode::Hovering { hand, .. }
            | InteractionMode::ClickingOrDragging { hand, .. }
            | InteractionMode::Grabbing { hand, .. }
            | InteractionMode::WristInteracting { hand, .. }
            | InteractionMode::BarInteracting { hand, .. }
            | InteractionMode::MonitorRadial { hand, .. } => Some(hand),
            InteractionMode::Idle | InteractionMode::Hidden => None,
        }
    }

    /// Returns `true` when the high-priority OpenVR action set should be active.
    #[must_use]
    pub const fn is_high_priority_active(&self) -> bool {
        self.high_priority_hand().is_some()
    }

    /// Returns the hand that should drive the scoped scroll action set while hovering
    /// a desktop or scrollable wrist satellite (`WristBattery` / `WristToast`).
    #[must_use]
    pub const fn scroll_action_hand(&self) -> Option<Hand> {
        match self.mode {
            InteractionMode::Hovering {
                hand,
                target: OverlayId::Desktop(_),
                ..
            } => Some(hand),
            InteractionMode::WristInteracting { hand, .. }
                if matches!(
                    self.wrist.hovered_surface,
                    Some(OverlayId::WristBattery | OverlayId::WristToast)
                ) =>
            {
                Some(hand)
            }
            _ => None,
        }
    }

    /// Returns the hand that should drive the grab depth action set while grabbing.
    #[must_use]
    pub const fn grab_depth_hand(&self) -> Option<Hand> {
        match self.mode {
            InteractionMode::Grabbing { hand, .. } => Some(hand),
            _ => None,
        }
    }

    pub(super) fn controller<'a>(&self, input: &'a FrameInput, hand: Hand) -> &'a ControllerSample {
        match hand {
            Hand::Left => &input.left,
            Hand::Right => &input.right,
        }
    }

    pub(super) fn prev_edges(&self, hand: Hand) -> [bool; 5] {
        match hand {
            Hand::Left => self.prev_left,
            Hand::Right => self.prev_right,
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
        let le = edges_of(&input.left);
        let re = edges_of(&input.right);
        if (le[1] && !self.prev_left[1]) || (re[1] && !self.prev_right[1]) {
            self.toggle_desktop(input.hmd_pose, out);
        }
        if ((le[2] && !self.prev_left[2]) || (re[2] && !self.prev_right[2]))
            && (self.keyboard_visible || self.is_desktop_visible())
        {
            self.set_keyboard_visible(!self.keyboard_visible, out);
        }
        if (le[3] && !self.prev_left[3]) || (re[3] && !self.prev_right[3]) {
            self.cycle_focused_monitor(out);
        }
        if (le[4] && !self.prev_left[4]) || (re[4] && !self.prev_right[4]) {
            self.reset_pose(input.hmd_pose, out);
        }
    }

    pub(super) fn sync_high_priority_and_laser(
        &mut self,
        laser: LaserVisual,
        out: &mut CommandBuffer,
    ) {
        let hp = self.is_high_priority_active();
        if hp != self.last_high_priority {
            self.last_high_priority = hp;
            out.push(AppCommand::SetHighPriorityActionSet { active: hp });
        }
        if laser.visible || self.last_laser_visible {
            self.last_laser_visible = laser.visible;
            out.push(AppCommand::UpdateLaser(laser));
        }
    }
}
