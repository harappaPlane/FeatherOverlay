use glam::Vec3;

use crate::commands::{CommandBuffer, emit_haptic};
use crate::math;
use crate::types::{FrameInput, Hand, HapticKind, LaserVisual, OverlayId};

use super::helpers::hand_idx;
use super::interaction_choice::{HitChoice, best_choice};
use super::{AppState, InteractionMode, bar_step};

impl AppState {
    pub(super) fn try_start_overlay_grab(
        &mut self,
        input: &FrameInput,
        out: &mut CommandBuffer,
    ) -> bool {
        for hand in [self.active_hand, self.active_hand.other()] {
            if hand != self.active_hand && self.active_hand_busy() {
                break;
            }
            let ctrl = *self.controller(input, hand);
            if self.hands.grab_rising(hand, &ctrl)
                && let Some((target, overlay_hit)) = self.raycast_best(hand, &ctrl)
                && matches!(
                    target,
                    OverlayId::Desktop(_) | OverlayId::Keyboard | OverlayId::Settings
                )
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
                    self.start_grab(hand, target, &ctrl, out);
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn step_idle_or_hover(
        &mut self,
        input: &FrameInput,
        trigger_rising: [bool; 2],
        kb_active: [bool; 2],
        out: &mut CommandBuffer,
    ) -> Option<(Hand, LaserVisual)> {
        let other_hand = self.active_hand.other();
        let cur_ctrl = *self.controller(input, self.active_hand);
        let other_ctrl = *self.controller(input, other_hand);

        let cur_choice = if kb_active[hand_idx(self.active_hand)] {
            None
        } else {
            best_choice(self, self.active_hand, &cur_ctrl)
        };
        let other_choice = if kb_active[hand_idx(other_hand)] {
            None
        } else {
            best_choice(self, other_hand, &other_ctrl)
        };

        let non_kb_cur =
            cur_choice.filter(|c| !matches!(c, HitChoice::Overlay(OverlayId::Keyboard, _)));
        let non_kb_other =
            other_choice.filter(|c| !matches!(c, HitChoice::Overlay(OverlayId::Keyboard, _)));

        let switched = non_kb_other.is_some()
            && trigger_rising[hand_idx(other_hand)]
            && !self.active_hand_busy();
        if switched {
            self.active_hand = other_hand;
        }

        let hand = self.active_hand;
        let ctrl = if switched { other_ctrl } else { cur_ctrl };
        let Some(choice) = (if switched { non_kb_other } else { non_kb_cur }) else {
            self.pointer.scroll_accum = 0.0;
            self.mode = InteractionMode::Idle;
            return None;
        };
        let rising = !switched && trigger_rising[hand_idx(hand)];

        let laser = match choice {
            HitChoice::Bar(window_id, hit) => {
                self.pointer.scroll_accum = 0.0;
                bar_step::step_bar_hit(self, window_id, hand, &ctrl, hit, rising, input, out)
            }
            HitChoice::Overlay(OverlayId::Desktop(window_id), hit) => {
                if rising {
                    self.close_popover();
                    self.commit_gather(window_id, out);
                    self.focused_window = Some(window_id);
                }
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
                    self.keyboard.mark_held_modifiers_chord_used();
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
                    let prev_len = out.len();
                    self.pointer
                        .step_scroll(ctrl.stick.y, input.dt_secs, &self.config.input, out);
                    if out.len() > prev_len {
                        self.keyboard.mark_held_modifiers_chord_used();
                    }
                    self.mode = InteractionMode::Hovering {
                        hand,
                        target: OverlayId::Desktop(window_id),
                        uv: hit.uv,
                    };
                }
                let (origin, dir) = self.hands.controller_ray_for(hand, &ctrl);
                math::compute_laser_visual(
                    origin,
                    dir,
                    Vec3::from(input.hmd_pose.translation),
                    Some(hit),
                )
            }
            HitChoice::Overlay(OverlayId::Settings, hit) => {
                self.pointer.scroll_accum = 0.0;
                self.step_settings_hit(hand, &ctrl, hit, rising, input, out)
            }
            HitChoice::Overlay(_, _) => {
                self.pointer.scroll_accum = 0.0;
                self.mode = InteractionMode::Idle;
                return None;
            }
        };
        Some((hand, laser))
    }
}
