use glam::Vec3;

use crate::commands::CommandBuffer;
use crate::keyboard_layout::KeyboardLayout;
use crate::math;
use crate::types::{FrameInput, LaserVisual, MouseBtn, OverlayId};

use super::helpers::hand_idx;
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

        let (origin, dir) = math::controller_ray(ctrl.pose);
        let hmd_pos = Vec3::from(input.hmd_pose.translation);
        let hit = self.raycast_overlay(&ctrl, target);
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

    pub(super) fn step_idle_or_hover(
        &mut self,
        input: &FrameInput,
        trigger_rising: [bool; 2],
        out: &mut CommandBuffer,
    ) -> LaserVisual {
        let kb_layout = KeyboardLayout::for_kind(self.config.keyboard.layout);
        for hand in [self.active_hand, self.active_hand.other()] {
            let ctrl = *self.controller(input, hand);
            if ctrl.valid && ctrl.grab_pressed && !self.prev_edges(hand)[0] {
                self.active_hand = hand;
                self.keyboard.update_hover(kb_layout, None, out);
                let target = self
                    .raycast_best(&ctrl)
                    .map_or(OverlayId::Desktop, |(t, _)| t);
                self.start_grab(hand, target, &ctrl);
                return LaserVisual::default();
            }
        }

        let other_hand = self.active_hand.other();
        let cur_hit = self.raycast_best(self.controller(input, self.active_hand));
        let other_ctrl = *self.controller(input, other_hand);
        if self.raycast_best(&other_ctrl).is_some()
            && (trigger_rising[hand_idx(other_hand)] || cur_hit.is_none())
        {
            self.active_hand = other_hand;
        }

        let hand = self.active_hand;
        let ctrl = *self.controller(input, hand);
        let Some((target, hit)) = self.raycast_best(&ctrl) else {
            self.keyboard.update_hover(kb_layout, None, out);
            self.mode = InteractionMode::Idle;
            return LaserVisual::default();
        };

        if target == OverlayId::Desktop {
            self.keyboard.update_hover(kb_layout, None, out);
            if trigger_rising[hand_idx(hand)] {
                let click = self.pointer.begin_click(
                    input.now_ms,
                    ctrl.right_click_mod,
                    (&self.monitor_layout, self.current_monitor_idx),
                    hit.uv,
                    &self.config.input,
                    out,
                );
                self.mode = InteractionMode::ClickingOrDragging {
                    hand,
                    target,
                    button: click.button,
                    press_screen_px: click.press_px,
                    raw_press_px: click.raw_press_px,
                    press_abs: click.press_abs,
                    is_dragging: false,
                };
            } else {
                self.pointer.emit_hover_move(
                    &self.monitor_layout,
                    self.current_monitor_idx,
                    hit.uv,
                    out,
                );
                self.pointer
                    .step_scroll(ctrl.stick.y, input.dt_secs, &self.config.input, out);
                self.mode = InteractionMode::Hovering {
                    hand,
                    target,
                    uv: hit.uv,
                };
            }
        } else {
            self.keyboard.update_hover(kb_layout, Some(hit.uv), out);
            if trigger_rising[hand_idx(hand)] {
                if let Some((_, key_def)) = kb_layout.hit_test(hit.uv) {
                    self.keyboard
                        .press_key(key_def, self.config.keyboard.layout, out);
                }
                self.mode = InteractionMode::ClickingOrDragging {
                    hand,
                    target,
                    button: MouseBtn::Left,
                    press_screen_px: (0, 0),
                    raw_press_px: (0, 0),
                    press_abs: None,
                    is_dragging: false,
                };
            } else {
                self.mode = InteractionMode::Hovering {
                    hand,
                    target,
                    uv: hit.uv,
                };
            }
        }

        let (origin, dir) = math::controller_ray(ctrl.pose);
        math::compute_laser_visual(
            origin,
            dir,
            Vec3::from(input.hmd_pose.translation),
            Some(hit),
        )
    }
}
