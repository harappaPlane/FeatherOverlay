use app::haptic_pulse;
use domain::{AppConfig, AppState, HapticKind, MonitorLayout};

const ALL_KINDS: [HapticKind; 6] = [
    HapticKind::HoverTick,
    HapticKind::KeyboardHoverTick,
    HapticKind::KeyPress,
    HapticKind::KeyRepeat,
    HapticKind::ButtonConfirm,
    HapticKind::Notification,
];

fn state_with(input: f32, keyboard: f32, notifications: f32) -> AppState {
    let mut cfg = AppConfig::default();
    cfg.input.haptics_intensity = input;
    cfg.keyboard.haptics_intensity = keyboard;
    cfg.notifications.haptics_intensity = notifications;
    AppState::new(cfg, MonitorLayout::default())
}

fn amplitude(kind: HapticKind, state: &AppState) -> f32 {
    let (duration, frequency, amplitude) = haptic_pulse(kind, state);
    assert!(
        duration.is_finite() && duration > 0.0,
        "{kind:?} duration must be finite and positive, got {duration}"
    );
    assert!(
        frequency.is_finite() && frequency > 0.0,
        "{kind:?} frequency must be finite and positive, got {frequency}"
    );
    assert!(
        amplitude.is_finite() && amplitude >= 0.0,
        "{kind:?} amplitude must be finite and non-negative, got {amplitude}"
    );
    amplitude
}

#[test]
fn keyboard_haptics_scale_with_keyboard_intensity_only() {
    let base = state_with(0.10, 0.80, 0.30);
    let hover = amplitude(HapticKind::KeyboardHoverTick, &base);
    let press = amplitude(HapticKind::KeyPress, &base);
    let repeat = amplitude(HapticKind::KeyRepeat, &base);
    assert!(hover > 0.0, "keyboard hover tick must fire when enabled");
    assert!(press > 0.0, "key press must fire when enabled");
    assert!(repeat > 0.0, "key repeat must fire when enabled");

    // Raising `input.haptics_intensity` must not affect keyboard pulse kinds.
    let input_high = state_with(0.95, 0.80, 0.30);
    assert_eq!(amplitude(HapticKind::KeyboardHoverTick, &input_high), hover);
    assert_eq!(amplitude(HapticKind::KeyPress, &input_high), press);
    assert_eq!(amplitude(HapticKind::KeyRepeat, &input_high), repeat);

    // Raising `keyboard.haptics_intensity` must increase all keyboard pulses.
    let keyboard_high = state_with(0.10, 1.0, 0.30);
    assert!(amplitude(HapticKind::KeyboardHoverTick, &keyboard_high) > hover);
    assert!(amplitude(HapticKind::KeyPress, &keyboard_high) > press);
    assert!(amplitude(HapticKind::KeyRepeat, &keyboard_high) > repeat);
}

#[test]
fn keyboard_haptics_are_suppressed_at_zero_even_with_input_active() {
    let state = state_with(0.90, 0.0, 0.90);
    assert_eq!(amplitude(HapticKind::KeyboardHoverTick, &state), 0.0);
    assert_eq!(amplitude(HapticKind::KeyPress, &state), 0.0);
    assert_eq!(amplitude(HapticKind::KeyRepeat, &state), 0.0);

    // Other pulse families remain active, confirming only keyboard haptics are muted.
    assert!(amplitude(HapticKind::HoverTick, &state) > 0.0);
    assert!(amplitude(HapticKind::ButtonConfirm, &state) > 0.0);
    assert!(amplitude(HapticKind::Notification, &state) > 0.0);
}

#[test]
fn pointer_haptics_scale_with_input_intensity_only() {
    let base = state_with(0.75, 0.10, 0.30);
    let hover = amplitude(HapticKind::HoverTick, &base);
    let confirm = amplitude(HapticKind::ButtonConfirm, &base);
    assert!(hover > 0.0);
    assert!(confirm > 0.0);

    // Changing keyboard intensity must not affect pointer pulse kinds.
    let keyboard_high = state_with(0.75, 1.0, 0.30);
    assert_eq!(amplitude(HapticKind::HoverTick, &keyboard_high), hover);
    assert_eq!(
        amplitude(HapticKind::ButtonConfirm, &keyboard_high),
        confirm
    );

    let input_low = state_with(0.25, 0.10, 0.30);
    assert!(amplitude(HapticKind::HoverTick, &input_low) < hover);
    assert!(amplitude(HapticKind::ButtonConfirm, &input_low) < confirm);

    let input_zero = state_with(0.0, 0.90, 0.30);
    assert_eq!(amplitude(HapticKind::HoverTick, &input_zero), 0.0);
    assert_eq!(amplitude(HapticKind::ButtonConfirm, &input_zero), 0.0);
}

#[test]
fn notification_haptics_scale_with_notification_intensity_only() {
    let base = state_with(1.0, 1.0, 0.40);
    let pulse = amplitude(HapticKind::Notification, &base);
    assert!(pulse > 0.0);

    // Zeroing input/keyboard intensities leaves notification haptics unchanged.
    let others_zero = state_with(0.0, 0.0, 0.40);
    assert_eq!(amplitude(HapticKind::Notification, &others_zero), pulse);

    let lower = state_with(1.0, 1.0, 0.20);
    assert!(amplitude(HapticKind::Notification, &lower) < pulse);

    let notif_zero = state_with(1.0, 1.0, 0.0);
    assert_eq!(amplitude(HapticKind::Notification, &notif_zero), 0.0);
}

#[test]
fn haptic_amplitude_scales_linearly_and_clamps_out_of_range() {
    let full = state_with(1.0, 1.0, 1.0);
    let half = state_with(0.5, 0.5, 0.5);
    for kind in ALL_KINDS {
        let full_amp = amplitude(kind, &full);
        let half_amp = amplitude(kind, &half);
        assert!(full_amp > 0.0, "{kind:?} must fire at intensity 1.0");
        assert!(
            (half_amp - full_amp * 0.5).abs() <= 1e-5,
            "{kind:?} should scale linearly: half={half_amp}, full={full_amp}"
        );
    }

    // Values above 1.0 clamp to full intensity rather than exceeding base amplitude.
    let over = state_with(5.0, 5.0, 5.0);
    for kind in ALL_KINDS {
        let clamped = amplitude(kind, &over);
        assert!(clamped <= 1.0);
        assert!(
            (clamped - amplitude(kind, &full)).abs() <= 1e-5,
            "{kind:?} must clamp intensity > 1.0 to 1.0"
        );
    }

    // Negative intensities clamp to zero amplitude.
    let negative = state_with(-2.0, -2.0, -2.0);
    for kind in ALL_KINDS {
        assert_eq!(amplitude(kind, &negative), 0.0);
    }
}

#[test]
fn haptic_amplitude_handles_non_finite_intensities_safely() {
    let nan = state_with(f32::NAN, f32::NAN, f32::NAN);
    for kind in ALL_KINDS {
        assert_eq!(
            amplitude(kind, &nan),
            0.0,
            "NaN must yield 0.0 for {kind:?}"
        );
    }

    let positive_inf = state_with(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let negative_inf = state_with(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for kind in ALL_KINDS {
        for state in [&positive_inf, &negative_inf] {
            let amp = amplitude(kind, state);
            assert!(
                (0.0..=1.0).contains(&amp),
                "{kind:?} non-finite intensity must clamp into [0, 1], got {amp}"
            );
        }
    }
}
