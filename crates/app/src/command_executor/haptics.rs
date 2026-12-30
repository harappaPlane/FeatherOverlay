use domain::{AppState, Hand, HapticKind};
use vr_openvr::{VrContext, VrInputAdapter};

fn clamp_intensity(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Computes `(duration_secs, frequency_hz, amplitude)` for a haptic pulse.
#[must_use]
pub fn haptic_pulse(kind: HapticKind, state: &AppState) -> (f32, f32, f32) {
    let cfg = &state.config;
    let (duration, frequency, base_amp, intensity) = match kind {
        HapticKind::HoverTick => (0.004, 200.0, 0.10, cfg.input.haptics_intensity),
        HapticKind::KeyboardHoverTick => (0.004, 200.0, 0.10, cfg.keyboard.haptics_intensity),
        HapticKind::KeyPress => (0.040, 160.0, 0.95, cfg.keyboard.haptics_intensity),
        HapticKind::KeyRepeat => (0.010, 180.0, 0.35, cfg.keyboard.haptics_intensity),
        HapticKind::ButtonConfirm => (0.035, 140.0, 0.85, cfg.input.haptics_intensity),
        HapticKind::Notification => (0.060, 150.0, 1.0, cfg.notifications.haptics_intensity),
    };
    let amplitude = (base_amp * clamp_intensity(intensity)).clamp(0.0, 1.0);
    (duration, frequency, amplitude)
}

/// Dispatches a single OpenVR haptic pulse following the configured intensity.
pub(super) fn dispatch_haptic(
    vr_input: &VrInputAdapter,
    vr_ctx: &VrContext,
    state: &AppState,
    hand: Hand,
    kind: HapticKind,
) {
    let (duration, frequency, amplitude) = haptic_pulse(kind, state);
    if let Err(err) = vr_input.trigger_haptic(vr_ctx, hand, duration, frequency, amplitude) {
        log::error!("[haptic] trigger_haptic failed: {err}");
    }
}
