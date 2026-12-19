use glam::Vec3;

use crate::commands::CommandBuffer;
use crate::keyboard_layout::KeyboardLayout;
use crate::math;
use crate::types::{FrameInput, LaserVisual, OverlayId};

use super::{AppState, InteractionMode};

impl AppState {
    pub(super) fn step_active_click(
        &mut self,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) -> LaserVisual {
        let InteractionMode::ClickingOrDragging {
            hand,
            target,
            button,
            press_screen_px,
            raw_press_px,
            press_abs,
            mut is_dragging,
        } = self.mode
        else {
            return LaserVisual::default();
        };
        let ctrl = *self.controller(input, hand);
        let grab_override = ctrl.valid
            && ctrl.grab_pressed
            && !self.prev_edges(hand)[0]
            && !self.desktop_bar.locked
            && self.desktop_visible
            && (target != OverlayId::Keyboard || self.keyboard_visible);
        let released = !ctrl.valid
            || !ctrl.trigger_value.is_finite()
            || ctrl.trigger_value <= self.config.input.trigger_release_threshold
            || !self.desktop_visible
            || (target == OverlayId::Keyboard && !self.keyboard_visible);

        if grab_override {
            if target == OverlayId::Desktop {
                self.pointer.cancel_click(button, out);
            } else {
                let kb_layout = KeyboardLayout::for_kind(self.config.keyboard.layout);
                self.keyboard
                    .release_active_key(self.config.keyboard.layout, out);
                self.keyboard.update_hover(kb_layout, None, out);
            }
            self.start_grab(hand, target, &ctrl);
            return LaserVisual::default();
        }
        if released {
            if target == OverlayId::Desktop {
                self.pointer.end_click(
                    input.now_ms,
                    button,
                    is_dragging,
                    press_screen_px,
                    press_abs,
                    out,
                );
            } else {
                self.keyboard
                    .release_active_key(self.config.keyboard.layout, out);
            }
            self.mode = if self.desktop_visible {
                InteractionMode::Idle
            } else {
                InteractionMode::Hidden
            };
            return LaserVisual::default();
        }

        let (origin, dir) = self.controller_ray_for(hand, &ctrl);
        let hmd_pos = Vec3::from(input.hmd_pose.translation);
        let hit = self.raycast_overlay(hand, &ctrl, target);
        if target == OverlayId::Desktop {
            if let Some(h) = hit {
                self.pointer.step_drag(
                    raw_press_px,
                    &mut is_dragging,
                    &self.monitor_layout,
                    self.current_monitor_idx,
                    h.uv,
                    out,
                );
                self.mode = InteractionMode::ClickingOrDragging {
                    hand,
                    target,
                    button,
                    press_screen_px,
                    raw_press_px,
                    press_abs,
                    is_dragging,
                };
            }
        } else {
            let kb_layout = KeyboardLayout::for_kind(self.config.keyboard.layout);
            let hovered_id = hit.and_then(|h| kb_layout.hit_test(h.uv)).map(|(id, _)| id);
            if let Some((pressed_id, _, _, _)) = self.keyboard.pressed_key {
                if hovered_id != Some(pressed_id) {
                    if self.keyboard.hovered_key == Some(pressed_id) {
                        self.keyboard.hovered_key = None;
                    }
                    self.keyboard
                        .release_active_key(self.config.keyboard.layout, out);
                    self.keyboard
                        .update_hover(kb_layout, hit.map(|h| h.uv), out);
                }
            } else {
                self.keyboard
                    .update_hover(kb_layout, hit.map(|h| h.uv), out);
            }
        }
        math::compute_laser_visual(origin, dir, hmd_pos, hit)
    }
}
