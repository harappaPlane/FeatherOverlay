use glam::Vec3;

use crate::commands::{CommandBuffer, emit_haptic};
use crate::keyboard_layout::KeyboardLayout;
use crate::math::{self, RayHit};
use crate::types::{
    ControllerSample, FrameInput, Hand, HapticKind, LaserVisual, MouseBtn, OverlayId,
};

use super::helpers::hand_idx;
use super::{AppState, InteractionMode, bar_step};

#[derive(Clone, Copy)]
enum HitChoice {
    Bar(RayHit),
    Overlay(OverlayId, RayHit),
}

impl HitChoice {
    const fn distance(self) -> f32 {
        match self {
            Self::Bar(hit) | Self::Overlay(_, hit) => hit.distance,
        }
    }
}

fn best_choice(state: &AppState, hand: Hand, ctrl: &ControllerSample) -> Option<HitChoice> {
    let bar = bar_step::raycast_desktop_bar_for_hand(state, hand, ctrl);
    let overlay = state.raycast_best(hand, ctrl);
    match (bar, overlay) {
        (Some((bar_hit, _)), Some((target, overlay_hit))) => {
            if target == OverlayId::Desktop
                || HitChoice::Bar(bar_hit).distance() <= overlay_hit.distance
            {
                Some(HitChoice::Bar(bar_hit))
            } else {
                Some(HitChoice::Overlay(target, overlay_hit))
            }
        }
        (Some((bar_hit, _)), None) => Some(HitChoice::Bar(bar_hit)),
        (None, Some((target, overlay_hit))) => Some(HitChoice::Overlay(target, overlay_hit)),
        (None, None) => None,
    }
}

fn close_picker_on_click(state: &mut AppState, trigger_rising: bool) {
    if trigger_rising && state.desktop_bar.picker_open {
        state.desktop_bar.picker_open = false;
        state.desktop_bar.dirty = true;
    }
}

impl AppState {
    pub(super) fn step_idle_or_hover(
        &mut self,
        input: &FrameInput,
        trigger_rising: [bool; 2],
        out: &mut CommandBuffer,
    ) -> LaserVisual {
        let kb_layout = KeyboardLayout::for_kind(self.config.keyboard.layout);
        if !self.desktop_bar.locked {
            for hand in [self.active_hand, self.active_hand.other()] {
                let ctrl = *self.controller(input, hand);
                if ctrl.valid
                    && ctrl.grab_pressed
                    && !self.prev_edges(hand)[0]
                    && let Some((target, _)) = self.raycast_best(hand, &ctrl)
                {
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
        if other_choice.is_some() && (trigger_rising[hand_idx(other_hand)] || cur_choice.is_none())
        {
            self.active_hand = other_hand;
        }

        let hand = self.active_hand;
        let ctrl = *self.controller(input, hand);
        let Some(choice) = best_choice(self, hand, &ctrl) else {
            self.pointer.scroll_accum = 0.0;
            self.keyboard.update_hover(kb_layout, None, out);
            self.mode = InteractionMode::Idle;
            return LaserVisual::default();
        };

        match choice {
            HitChoice::Bar(hit) => {
                self.pointer.scroll_accum = 0.0;
                self.keyboard.update_hover(kb_layout, None, out);
                bar_step::step_bar_hit(
                    self,
                    hand,
                    &ctrl,
                    hit,
                    trigger_rising[hand_idx(hand)],
                    input.hmd_pose,
                    out,
                )
            }
            HitChoice::Overlay(OverlayId::Desktop, hit) => {
                close_picker_on_click(self, trigger_rising[hand_idx(hand)]);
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
                    emit_haptic(self, hand, HapticKind::ButtonConfirm, out);
                    self.mode = InteractionMode::ClickingOrDragging {
                        hand,
                        target: OverlayId::Desktop,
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
                        target: OverlayId::Desktop,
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
                close_picker_on_click(self, trigger_rising[hand_idx(hand)]);
                let prev_hovered = self.keyboard.hovered_key;
                self.keyboard.update_hover(kb_layout, Some(hit.uv), out);
                if prev_hovered != self.keyboard.hovered_key && self.keyboard.hovered_key.is_some()
                {
                    emit_haptic(self, hand, HapticKind::HoverTick, out);
                }
                if trigger_rising[hand_idx(hand)] {
                    if let Some((_, key_def)) = kb_layout.hit_test(hit.uv) {
                        self.keyboard
                            .press_key(key_def, self.config.keyboard.layout, out);
                        emit_haptic(self, hand, HapticKind::KeyPress, out);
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
