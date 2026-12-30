use crate::common;

use common::{aim_at_keyboard_key, frame, single_monitor, tap_keyboard};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, Hand, HapticKind, KeyKind, KeyboardLayout,
    KeyboardLayoutKind, KeyboardSize, OverlayId, new_command_buffer,
};

fn setup() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.keyboard.layout = KeyboardLayoutKind::Jis;
    cfg.keyboard.size = KeyboardSize::Compact;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut t = 0_u64;
    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    t += 10;
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    t += 10;
    state.tick(&frame(t, ControllerSample::default()), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    (cfg, state, cmds, t)
}

#[test]
fn close_key_hides_keyboard_emits_keypress_haptic_and_releases_sticky_modifiers() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let layout = KeyboardLayout::for_preset(cfg.keyboard.layout, cfg.keyboard.size);
    let close = *layout
        .keys()
        .iter()
        .find(|k| k.kind == KeyKind::CloseKeyboard)
        .expect("CloseKeyboard key missing");
    assert_eq!(close.label, "×");

    let _ = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    let _ = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    assert_eq!(state.keyboard.shift.state, StickyState::Locked);

    let mut close_sample = aim_at_keyboard_key(&state, cfg.keyboard.layout, close.label);
    close_sample.trigger_value = 0.9;
    t += 10;
    state.tick(&frame(t, close_sample), &cfg, &mut cmds);

    assert!(!state.keyboard_visible, "close key must hide keyboard");
    assert!(cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Keyboard,
        visible: false,
    }));
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            AppCommand::TriggerHaptic {
                hand: Hand::Right,
                kind: HapticKind::KeyPress,
            }
        )),
        "close key must emit KeyPress haptic"
    );
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x2A,
        extended: false,
        pressed: false,
    }));
    assert_eq!(state.keyboard.shift.state, StickyState::Off);

    close_sample.trigger_value = 0.0;
    t += 10;
    state.tick(&frame(t, close_sample), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    assert!(!cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Keyboard,
        visible: true,
    }));
}

#[test]
fn close_key_press_haptic_respects_keyboard_haptics_intensity_zero() {
    let (mut cfg, mut state, mut cmds, mut t) = setup();
    cfg.keyboard.haptics_intensity = 0.0;
    // Re-sync external config into state before pressing close.
    t += 10;
    state.tick(&frame(t, ControllerSample::default()), &cfg, &mut cmds);

    let mut close_sample = aim_at_keyboard_key(&state, cfg.keyboard.layout, "×");
    close_sample.trigger_value = 0.9;
    t += 10;
    state.tick(&frame(t, close_sample), &cfg, &mut cmds);

    assert!(!state.keyboard_visible);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::TriggerHaptic { .. })),
        "keyboard haptics_intensity=0 must suppress close KeyPress haptic"
    );
}
