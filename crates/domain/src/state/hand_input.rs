use glam::Vec3;

use crate::config::InputConfig;
use crate::math;
use crate::pointer_filter::PointerFilter;
use crate::types::{ControllerSample, FrameInput, Hand};

use super::helpers::{hand_idx, sample_ready};

/// Per-hand input tracking, trigger/grab edge latches, and pointer smoothing state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct HandInputState {
    prev_left: [bool; 5],
    prev_right: [bool; 5],
    prev_trigger_down: [bool; 2],
    prev_actions_sampled: [bool; 2],
    trigger_rearm: [bool; 2],
    grab_rearm: [bool; 2],
    pointer_filters: [PointerFilter; 2],
    filtered_rays: [Option<(Vec3, Vec3)>; 2],
}

impl Default for HandInputState {
    fn default() -> Self {
        Self::new()
    }
}

impl HandInputState {
    /// Creates a new [`HandInputState`] matching the original `AppState::new` initial values.
    #[must_use]
    pub(super) fn new() -> Self {
        Self {
            prev_left: [false; 5],
            prev_right: [false; 5],
            prev_trigger_down: [false; 2],
            prev_actions_sampled: [true, true],
            trigger_rearm: [false; 2],
            grab_rearm: [false; 2],
            pointer_filters: [PointerFilter::default(); 2],
            filtered_rays: [None; 2],
        }
    }

    const fn prev_edges(&self, hand: Hand) -> [bool; 5] {
        match hand {
            Hand::Left => self.prev_left,
            Hand::Right => self.prev_right,
        }
    }

    /// Updates per-hand One-Euro pointer filters and caches the filtered rays for this tick.
    pub(super) fn update_pointer_filters(&mut self, input: &FrameInput, smoothing: f32) {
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

    /// Computes `(down, rising)` trigger flags for both hands using hysteresis and rearm guards.
    pub(super) fn compute_trigger_edges(
        &self,
        input: &FrameInput,
        ic: &InputConfig,
    ) -> ([bool; 2], [bool; 2]) {
        let mut down = [false; 2];
        let mut rising = [false; 2];
        for (idx, ctrl) in [&input.left, &input.right].into_iter().enumerate() {
            if !sample_ready(ctrl) {
                continue;
            }
            if self.prev_actions_sampled[idx] && !self.trigger_rearm[idx] {
                down[idx] = next_trigger_down(self.prev_trigger_down[idx], ctrl, ic);
                rising[idx] = !self.prev_trigger_down[idx] && down[idx];
            } else {
                down[idx] = ctrl.trigger_value.is_finite()
                    && ctrl.trigger_value > ic.trigger_release_threshold;
            }
        }
        (down, rising)
    }

    /// Returns rising edges for `[toggle_overlay, toggle_keyboard, switch_monitor, reset_pose]`.
    #[must_use]
    pub(super) fn global_rising_edges(&self, input: &FrameInput) -> [bool; 4] {
        let le = edges_of(&input.left);
        let re = edges_of(&input.right);
        [
            (le[1] && !self.prev_left[1]) || (re[1] && !self.prev_right[1]),
            (le[2] && !self.prev_left[2]) || (re[2] && !self.prev_right[2]),
            (le[3] && !self.prev_left[3]) || (re[3] && !self.prev_right[3]),
            (le[4] && !self.prev_left[4]) || (re[4] && !self.prev_right[4]),
        ]
    }

    /// True only on a sampled grab transition from up to down without pending rearm.
    #[must_use]
    pub(super) fn grab_rising(&self, hand: Hand, ctrl: &ControllerSample) -> bool {
        let idx = hand_idx(hand);
        sample_ready(ctrl)
            && self.prev_actions_sampled[idx]
            && !self.grab_rearm[idx]
            && ctrl.grab_pressed
            && !self.prev_edges(hand)[0]
    }

    /// Returns the cached filtered ray for `hand`, falling back to the raw controller ray.
    #[must_use]
    pub(super) fn controller_ray_for(&self, hand: Hand, ctrl: &ControllerSample) -> (Vec3, Vec3) {
        self.filtered_rays[hand_idx(hand)].unwrap_or_else(|| math::controller_ray(ctrl.pose))
    }

    /// Infers which hand owns `ctrl` by comparing its origin against the cached filtered rays.
    #[must_use]
    pub(super) fn infer_hand(&self, ctrl: &ControllerSample) -> Hand {
        let raw_origin = Vec3::from(ctrl.pose.translation);
        match (self.filtered_rays[0], self.filtered_rays[1]) {
            (Some((left, _)), Some((right, _))) => {
                if (raw_origin - left).length_squared() <= (raw_origin - right).length_squared() {
                    Hand::Left
                } else {
                    Hand::Right
                }
            }
            (Some(_), None) => Hand::Left,
            (None, Some(_)) => Hand::Right,
            (None, None) => Hand::Left,
        }
    }

    /// Updates sampling/rearm latches using previous-frame edges, then stores current-frame edges.
    pub(super) fn finish_tick(&mut self, input: &FrameInput, cur_trigger_down: [bool; 2]) {
        let prev_grab = [self.prev_left[0], self.prev_right[0]];
        for (idx, ctrl) in [&input.left, &input.right].into_iter().enumerate() {
            if !ctrl.valid {
                if self.prev_trigger_down[idx] {
                    self.trigger_rearm[idx] = true;
                }
                if prev_grab[idx] {
                    self.grab_rearm[idx] = true;
                }
                if !ctrl.actions_sampled {
                    self.prev_actions_sampled[idx] = false;
                }
            } else {
                if ctrl.actions_sampled {
                    if !ctrl.trigger_value.is_finite() {
                        if self.prev_trigger_down[idx] {
                            self.trigger_rearm[idx] = true;
                        }
                    } else if !cur_trigger_down[idx] {
                        self.trigger_rearm[idx] = false;
                    }
                    if !ctrl.grab_pressed {
                        self.grab_rearm[idx] = false;
                    }
                }
                self.prev_actions_sampled[idx] = ctrl.actions_sampled;
            }
        }
        self.prev_left = edges_of(&input.left);
        self.prev_right = edges_of(&input.right);
        self.prev_trigger_down = cur_trigger_down;
    }
}

const fn edges_of(c: &ControllerSample) -> [bool; 5] {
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

fn next_trigger_down(prev: bool, ctrl: &ControllerSample, ic: &InputConfig) -> bool {
    if !ctrl.valid
        || !ctrl.trigger_value.is_finite()
        || ctrl.trigger_value <= ic.trigger_release_threshold
    {
        false
    } else if ctrl.trigger_value >= ic.trigger_press_threshold {
        true
    } else {
        prev
    }
}
