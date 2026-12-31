use crate::commands::CommandBuffer;
use crate::config::AppConfig;
use crate::types::{FrameInput, Hand, LaserVisual, WallClockKey};

use super::hit_classify;
use super::{AppState, InteractionMode, bar_step, keyboard_step, wrist_hit_step, wrist_step};

impl AppState {
    /// Advances the state machine by one frame using an explicit minute-granularity
    /// wall-clock key for wrist watch clock redraws.
    pub fn tick_with_clock(
        &mut self,
        input: &FrameInput,
        cfg: &AppConfig,
        wall_clock: Option<WallClockKey>,
        out: &mut CommandBuffer,
    ) {
        out.clear();
        self.sync_external_config(cfg, out);
        let kb_layout = self.keyboard_layout();
        let kb_visible = self.keyboard_visible;
        self.keyboard
            .sync_os_locks(kb_layout, input.keyboard_locks, kb_visible, out);
        self.hands
            .update_pointer_filters(input, self.config.input.pointer_smoothing);
        self.flush_dirty_window_layouts(out);

        let (cur_trigger_down, trigger_rising) =
            self.hands.compute_trigger_edges(input, &self.config.input);
        self.handle_global_edges(input, out);
        let wrist_hit = wrist_step::update_wrist_and_raycast(self, input, wall_clock, out);
        let closest_hits = [
            hit_classify::closest_hit_for_hand(self, Hand::Left, input, wrist_hit),
            hit_classify::closest_hit_for_hand(self, Hand::Right, input, wrist_hit),
        ];
        let mut lasers = [LaserVisual::default(); 2];
        let mut wrist_active = false;

        if matches!(self.mode, InteractionMode::Grabbing { .. }) {
            self.keyboard
                .release_held_keys_and_hover(self.config.keyboard.layout, out);
            self.step_active_grab(input, cur_trigger_down, out);
        } else if let Some(mode_hand) = self.active_modal_hand() {
            let non_kb_busy = hit_classify::non_keyboard_busy_hands(self);
            let (modal_laser, w_act) = self.step_active_modal(input, out);
            wrist_active = w_act;
            if !matches!(self.mode, InteractionMode::Grabbing { .. }) {
                let (kb_lasers, _) = keyboard_step::step_keyboard_hands(
                    self,
                    input,
                    closest_hits,
                    non_kb_busy,
                    cur_trigger_down,
                    trigger_rising,
                    out,
                );
                lasers = kb_lasers;
                lasers[mode_hand.index()] = modal_laser;
            }
        } else {
            wrist_active = self.try_start_any_grab(input, wrist_hit, closest_hits, out);
            if !matches!(self.mode, InteractionMode::Grabbing { .. }) {
                let non_kb_busy = hit_classify::non_keyboard_busy_hands(self);
                let (kb_lasers, kb_active) = keyboard_step::step_keyboard_hands(
                    self,
                    input,
                    closest_hits,
                    non_kb_busy,
                    cur_trigger_down,
                    trigger_rising,
                    out,
                );
                lasers = kb_lasers;
                if let Some((opp_hand, target, hit)) = wrist_hit {
                    let opp_idx = opp_hand.index();
                    if !kb_active[opp_idx] {
                        if self.active_hand == opp_hand {
                            wrist_active = true;
                            lasers[opp_idx] = wrist_hit_step::step_wrist_hit(
                                self,
                                opp_hand,
                                target,
                                hit,
                                input,
                                trigger_rising[opp_idx],
                                out,
                            );
                        } else if !self.active_hand_busy() && trigger_rising[opp_idx] {
                            self.active_hand = opp_hand;
                            wrist_active = true;
                            lasers[opp_idx] = wrist_hit_step::step_wrist_hit(
                                self, opp_hand, target, hit, input, false, out,
                            );
                        }
                    }
                }
                if !wrist_active {
                    if !self.is_desktop_visible() && !self.settings.visible {
                        self.mode = InteractionMode::Hidden;
                    } else if let Some((h, laser)) =
                        self.step_idle_or_hover(input, trigger_rising, kb_active, out)
                    {
                        lasers[h.index()] = laser;
                    }
                }
            }
        }

        if !wrist_active {
            wrist_step::clear_wrist_interaction(self);
        }
        wrist_step::flush_wrist_redraw(self, out);
        self.clear_settings_interaction();
        self.flush_settings_redraw(out);
        bar_step::clear_bar_interaction(self);
        bar_step::flush_bar_redraw(self, out);
        let hp_hands = keyboard_step::finalize_lasers_and_high_priority(
            self,
            input,
            closest_hits,
            &mut lasers,
        );
        self.sync_high_priority_and_laser(lasers, hp_hands, out);
        self.hands.finish_tick(input, cur_trigger_down);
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
