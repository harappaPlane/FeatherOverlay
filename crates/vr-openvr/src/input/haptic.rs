use domain::Hand;

use crate::context::VrContext;
use crate::error::VrResult;

use super::VrInputAdapter;
use super::actions::trigger_haptic_from_table;

impl VrInputAdapter {
    /// Triggers a haptic vibration pulse on the given hand via `IVRInput`.
    pub fn trigger_haptic(
        &self,
        ctx: &VrContext,
        hand: Hand,
        duration_secs: f32,
        frequency_hz: f32,
        amplitude: f32,
    ) -> VrResult<()> {
        let restrict_to_device = match hand {
            Hand::Left => self.left_source,
            Hand::Right => self.right_source,
        };
        // SAFETY: `input_fn` is valid for the lifetime of `ctx`.
        let input = unsafe { &*ctx.input_fn() };
        trigger_haptic_from_table(
            input,
            self.haptic,
            restrict_to_device,
            duration_secs,
            frequency_hz,
            amplitude,
        )
    }
}
