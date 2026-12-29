use crate::common;

use common::{aim_at_keyboard_key, frame, single_monitor, tap_keyboard};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyboardLayoutKind, new_command_buffer,
};

fn setup() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.keyboard.layout = KeyboardLayoutKind::Jis;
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

fn full_redraw_count(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, AppCommand::RedrawKeyboardFull))
        .count()
}

#[test]
fn shift_redraws_full_texture_on_active_boolean_transitions_only() {
    let (cfg, mut state, mut cmds, mut t) = setup();

    let first = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    assert_eq!(
        full_redraw_count(&first),
        1,
        "Off -> OneShot must emit RedrawKeyboardFull"
    );
    assert_eq!(state.keyboard.shift.state, StickyState::OneShot);

    let second = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    assert_eq!(
        full_redraw_count(&second),
        0,
        "OneShot -> Locked must not emit extra RedrawKeyboardFull"
    );
    assert_eq!(state.keyboard.shift.state, StickyState::Locked);

    let third = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    assert_eq!(
        full_redraw_count(&third),
        1,
        "Locked -> Off must emit RedrawKeyboardFull"
    );
    assert_eq!(state.keyboard.shift.state, StickyState::Off);
}

#[test]
fn auto_releasing_oneshot_shift_after_normal_key_emits_full_redraw() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let arm = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    assert_eq!(full_redraw_count(&arm), 1);
    assert_eq!(state.keyboard.shift.state, StickyState::OneShot);

    let mut key_a = aim_at_keyboard_key(&state, cfg.keyboard.layout, "a");
    key_a.trigger_value = 0.9;
    t += 10;
    state.tick(&frame(t, key_a), &cfg, &mut cmds);
    assert_eq!(state.keyboard.shift.state, StickyState::OneShot);

    key_a.trigger_value = 0.0;
    t += 10;
    state.tick(&frame(t, key_a), &cfg, &mut cmds);
    assert_eq!(state.keyboard.shift.state, StickyState::Off);
    assert!(
        full_redraw_count(&cmds) >= 1,
        "auto-releasing OneShot Shift must emit RedrawKeyboardFull"
    );
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1E,
        extended: false,
        pressed: false,
    }));
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x2A,
        extended: false,
        pressed: false,
    }));
}
