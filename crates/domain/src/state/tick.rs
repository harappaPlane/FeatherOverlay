use crate::commands::CommandBuffer;
use crate::config::AppConfig;
use crate::math;
use crate::types::{FrameInput, Hand, LaserVisual, WallClockKey};

use super::helpers::hand_idx;
use super::lifecycle::edges_of;
use super::{
    AppState, InteractionMode, bar_drag, bar_radial, bar_step, wrist_drag_scroll, wrist_grab,
    wrist_hit_step, wrist_step,
};

impl AppState {
    fn update_pointer_filters(&mut self, input: &FrameInput) {
        let smoothing = self.config.input.pointer_smoothing;
        let hands = [(Hand::Left, &input.left), (Hand::Right, &input.right)];
        for (hand, ctrl) in hands {
            let idx = hand_idx(hand);
            if ctrl.valid {
                let (origin, dir) = math::controller_ray(ctrl.pose);
                let ray = self.pointer_filters[idx].filter(origin, dir, input.dt_secs, smoothing);
                self.filtered_rays[idx] = Some(ray);
            } else {
                self.pointer_filters[idx].reset();
                self.filtered_rays[idx] = None;
            }
        }
    }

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
        self.update_pointer_filters(input);
        self.flush_dirty_window_layouts(out);

        let (cur_trigger_down, trigger_rising) = self.compute_trigger_edges(input);

        self.handle_global_edges(input, out);
        let wrist_hit = wrist_step::update_wrist_and_raycast(self, input, wall_clock, out);
        let mut laser = LaserVisual::default();
        let mut wrist_active = false;

        if matches!(self.mode, InteractionMode::Grabbing { .. }) {
            self.step_active_grab(input, cur_trigger_down, out);
        } else if matches!(self.mode, InteractionMode::ClickingOrDragging { .. }) {
            laser = self.step_active_click(input, out);
        } else if matches!(
            self.mode,
            InteractionMode::BarInteracting {
                dragging_opacity: true,
                ..
            }
        ) {
            laser = bar_drag::step_active_opacity_drag(self, input, out);
        } else if matches!(self.mode, InteractionMode::MonitorRadial { .. }) {
            laser = bar_radial::step_monitor_radial(self, input, out);
        } else if self.wrist.scroll_drag.is_some() {
            let (drag_laser, active) = wrist_drag_scroll::step_active_scroll_drag(self, input, out);
            laser = drag_laser;
            wrist_active = active;
        } else {
            if let Some((opp_hand, target, hit)) = wrist_hit {
                let opp = *self.controller(input, opp_hand);
                let opp_idx = hand_idx(opp_hand);
                if self.active_hand == opp_hand {
                    wrist_active = true;
                    laser = wrist_hit_step::step_wrist_hit(
                        self,
                        opp_hand,
                        target,
                        hit,
                        input,
                        trigger_rising[opp_idx],
                        out,
                    );
                } else if !self.active_hand_busy() {
                    if self.grab_rising(opp_hand, &opp) {
                        self.active_hand = opp_hand;
                        wrist_active = true;
                        wrist_grab::start_wrist_grab(self, opp_hand, &opp, input, out);
                    } else if trigger_rising[opp_idx] {
                        self.active_hand = opp_hand;
                        wrist_active = true;
                        laser = wrist_hit_step::step_wrist_hit(
                            self, opp_hand, target, hit, input, false, out,
                        );
                    }
                }
            }
            if !wrist_active {
                if !self.is_desktop_visible() {
                    self.mode = InteractionMode::Hidden;
                } else {
                    laser = self.step_idle_or_hover(input, trigger_rising, out);
                }
            }
        }

        if !wrist_active {
            wrist_step::clear_wrist_interaction(self);
        }
        wrist_step::flush_wrist_redraw(self, out);
        bar_step::clear_bar_interaction(self);
        bar_step::flush_bar_redraw(self, out);
        self.sync_high_priority_and_laser(laser, out);
        self.update_input_latches(input, cur_trigger_down);
        self.prev_left = edges_of(&input.left);
        self.prev_right = edges_of(&input.right);
        self.prev_trigger_down = cur_trigger_down;
    }
}
