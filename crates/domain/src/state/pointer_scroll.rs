use crate::commands::{AppCommand, CommandBuffer};
use crate::config::InputConfig;

use super::pointer::PointerState;

const WHEEL_DELTA: i32 = 120;
const SCROLL_RATE_SCALE: f32 = 10.0;

impl PointerState {
    /// Accumulates vertical thumbstick input and emits `MouseWheel` in `WHEEL_DELTA` steps.
    pub fn step_scroll(
        &mut self,
        stick_y: f32,
        dt_secs: f32,
        cfg: &InputConfig,
        out: &mut CommandBuffer,
    ) {
        if !stick_y.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        if stick_y.abs() <= cfg.stick_deadzone {
            self.scroll_accum = 0.0;
            return;
        }
        let next =
            self.scroll_accum + stick_y * cfg.scroll_sensitivity * dt_secs * SCROLL_RATE_SCALE;
        let steps = next.trunc() as i32;
        if steps != 0 {
            let rem = next - steps as f32;
            self.scroll_accum = if rem.is_finite() { rem } else { 0.0 };
            out.push(AppCommand::MouseWheel {
                delta: steps.saturating_mul(WHEEL_DELTA),
            });
        } else {
            self.scroll_accum = if next.is_finite() { next } else { 0.0 };
        }
    }
}
