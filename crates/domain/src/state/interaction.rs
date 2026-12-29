use glam::Vec3;

use crate::commands::{CommandBuffer, emit_haptic, emit_keyboard_haptic};
use crate::keyboard_layout::KeyKind;
use crate::math;
use crate::types::{FrameInput, HapticKind, LaserVisual, MouseBtn, OverlayId};

use super::helpers::hand_idx;
use super::interaction_choice::{HitChoice, best_choice};
use super::{AppState, InteractionMode, bar_step};

impl AppState {
    pub(super) fn step_idle_or_hover(
        &mut self,
        input: &FrameInput,
        trigger_rising: [bool; 2],
        out: &mut CommandBuffer,
    ) -> LaserVisual {
        let kb_layout = self.keyboard_layout();
        for hand in [self.active_hand, self.active_hand.other()] {
            if hand != self.active_hand && self.active_hand_busy() {
                break;
            }
            let ctrl = *self.controller(input, hand);
            if self.grab_rising(hand, &ctrl)
                && let Some((target, overlay_hit)) = self.raycast_best(hand, &ctrl)
                && matches!(target, OverlayId::Desktop(_) | OverlayId::Keyboard)
            {
                let bar_blocks =
                    self.raycast_desktop_bar_opaque(hand, &ctrl)
                        .is_some_and(|(wid, bar_hit)| {
                            target == OverlayId::Desktop(wid)
                                || bar_hit.distance <= overlay_hit.distance
                        });
                if !bar_blocks {
                    if let OverlayId::Desktop(wid) = target {
                        self.commit_gather(wid, out);
                    }
                    self.active_hand = hand;
                    self.pointer.scroll_accum = 0.0;
                    self.keyboard.update_hover(kb_layout, None, out);
                    self.start_grab(hand, target, &ctrl);
                    return LaserVisual::default();
                }
            }
        }

        let other_hand = self.active_hand.other();
        let cur_ctrl = *self.controller(input, self.active_hand);
        let other_ctrl = *self.controller(input, other_hand);
        let cur_choice = best_choice(self, self.active_hand, &cur_ctrl);
        let other_choice = best_choice(self, other_hand, &other_ctrl);

        let switched = other_choice.is_some()
            && trigger_rising[hand_idx(other_hand)]
            && !self.active_hand_busy();
        if switched {
            self.active_hand = other_hand;
        }

        let hand = self.active_hand;
        let ctrl = if switched { other_ctrl } else { cur_ctrl };
        let Some(choice) = (if switched { other_choice } else { cur_choice }) else {
            self.pointer.scroll_accum = 0.0;
            self.keyboard.update_hover(kb_layout, None, out);
            self.mode = InteractionMode::Idle;
            return LaserVisual::default();
        };
        let rising = !switched && trigger_rising[hand_idx(hand)];

        match choice {
            HitChoice::Bar(window_id, hit) => {
                self.pointer.scroll_accum = 0.0;
                self.keyboard.update_hover(kb_layout, None, out);
                bar_step::step_bar_hit(self, window_id, hand, &ctrl, hit, rising, input, out)
            }
            HitChoice::Overlay(OverlayId::Desktop(window_id), hit) => {
                if rising {
                    self.close_popover();
                    self.commit_gather(window_id, out);
                    self.focused_window = Some(window_id);
                }
                self.keyboard.update_hover(kb_layout, None, out);
                let mon_idx = self.window(window_id).map_or(0, |w| w.monitor_idx);
                if rising {
                    let click = self.pointer.begin_click(
                        input.now_ms,
                        ctrl.right_click_mod,
                        (&self.monitor_layout, mon_idx),
                        hit.uv,
                        &self.config.input,
                        out,
                    );
                    emit_haptic(self, hand, HapticKind::ButtonConfirm, out);
                    self.mode = InteractionMode::ClickingOrDragging {
                        hand,
                        target: OverlayId::Desktop(window_id),
                        button: click.button,
                        press_screen_px: click.press_px,
                        raw_press_px: click.raw_press_px,
                        press_abs: click.press_abs,
                        is_dragging: false,
                    };
                } else {
                    self.pointer
                        .emit_hover_move(&self.monitor_layout, mon_idx, hit.uv, out);
                    self.pointer
                        .step_scroll(ctrl.stick.y, input.dt_secs, &self.config.input, out);
                    self.mode = InteractionMode::Hovering {
                        hand,
                        target: OverlayId::Desktop(window_id),
                        uv: hit.uv,
                    };
                }
                let (origin, dir) = self.controller_ray_for(hand, &ctrl);
                math::compute_laser_visual(
                    origin,
                    dir,
                    Vec3::from(input.hmd_pose.translation),
                    Some(hit),
                )
            }
            HitChoice::Overlay(target, hit) => {
                self.pointer.scroll_accum = 0.0;
                if rising {
                    self.close_popover();
                }
                let prev_hovered = self.keyboard.hovered_key;
                self.keyboard.update_hover(kb_layout, Some(hit.uv), out);
                if prev_hovered != self.keyboard.hovered_key && self.keyboard.hovered_key.is_some()
                {
                    emit_keyboard_haptic(self, hand, HapticKind::KeyboardHoverTick, out);
                }
                if rising {
                    if let Some((_, key_def)) = kb_layout.hit_test(hit.uv) {
                        if key_def.kind == KeyKind::CloseKeyboard {
                            emit_keyboard_haptic(self, hand, HapticKind::KeyPress, out);
                            self.set_keyboard_visible(false, out);
                            let (origin, dir) = self.controller_ray_for(hand, &ctrl);
                            return math::compute_laser_visual(
                                origin,
                                dir,
                                Vec3::from(input.hmd_pose.translation),
                                Some(hit),
                            );
                        }
                        self.keyboard
                            .press_key(key_def, self.config.keyboard.layout, out);
                        emit_keyboard_haptic(self, hand, HapticKind::KeyPress, out);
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
                let (origin, dir) = self.controller_ray_for(hand, &ctrl);
                math::compute_laser_visual(
                    origin,
                    dir,
                    Vec3::from(input.hmd_pose.translation),
                    Some(hit),
                )
            }
        }
    }
}
