use crate::common;

use common::{aim_at_keyboard_key, frame, single_monitor, tap_keyboard};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyVisualState, KeyboardLayout,
    KeyboardLayoutKind, new_command_buffer,
};

fn jis_key_id(label: &str) -> u8 {
    KeyboardLayout::for_kind(KeyboardLayoutKind::Jis)
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing JIS key {label}"))
        .id
}

#[test]
fn sticky_modifiers_oneshot_locked_and_safe_release() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut t = 0_u64;

    let mut toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    toggle.toggle_keyboard = false;
    t += 10;
    state.tick(&frame(t, toggle), &cfg, &mut cmds);

    // 1. Shift Off -> OneShot -> auto-release on normal key 'a' release
    let shift_cmds = tap_keyboard(&mut state, &cfg, "Shift", &mut t, &mut cmds);
    assert!(shift_cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x2A,
        extended: false,
        pressed: true,
    }));
    assert!(shift_cmds.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: jis_key_id("Shift"),
        state: KeyVisualState::OneShot,
    }));

    let mut a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    a.trigger_value = 0.9;
    t += 10;
    state.tick(&frame(t, a), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x2A,
        extended: false,
        pressed: false,
    }));
    a.trigger_value = 0.0;
    t += 10;
    state.tick(&frame(t, a), &cfg, &mut cmds);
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

    // 2. Ctrl Off -> OneShot -> Locked -> manual Off
    let c1 = tap_keyboard(&mut state, &cfg, "Ctrl", &mut t, &mut cmds);
    assert!(c1.contains(&AppCommand::KeyScanCode {
        scancode: 0x1D,
        extended: false,
        pressed: true,
    }));
    let c2 = tap_keyboard(&mut state, &cfg, "Ctrl", &mut t, &mut cmds);
    assert!(
        !c2.iter()
            .any(|x| matches!(x, AppCommand::KeyScanCode { .. }))
    );
    assert!(c2.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: jis_key_id("Ctrl"),
        state: KeyVisualState::Locked,
    }));
    let c3 = tap_keyboard(&mut state, &cfg, "Ctrl", &mut t, &mut cmds);
    assert!(c3.contains(&AppCommand::KeyScanCode {
        scancode: 0x1D,
        extended: false,
        pressed: false,
    }));

    // 3. Lock Alt, then hide keyboard -> safely releases Locked Alt
    tap_keyboard(&mut state, &cfg, "Alt", &mut t, &mut cmds);
    tap_keyboard(&mut state, &cfg, "Alt", &mut t, &mut cmds);
    t += 10;
    state.tick(
        &frame(
            t,
            ControllerSample {
                valid: true,
                toggle_keyboard: true,
                ..Default::default()
            },
        ),
        &cfg,
        &mut cmds,
    );
    assert!(!state.keyboard_visible);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x38,
        extended: false,
        pressed: false,
    }));
}

#[test]
fn win_key_is_oneshot_modifier_and_second_tap_fires_win() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut t = 0_u64;

    let mut toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    toggle.toggle_keyboard = false;
    t += 10;
    state.tick(&frame(t, toggle), &cfg, &mut cmds);

    // 1st tap: Win DOWN (OneShot), 2nd tap: Win UP (fires standalone Win).
    let w1 = tap_keyboard(&mut state, &cfg, "Win", &mut t, &mut cmds);
    assert!(w1.contains(&AppCommand::KeyScanCode {
        scancode: 0x5B,
        extended: true,
        pressed: true,
    }));
    assert!(w1.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: jis_key_id("Win"),
        state: KeyVisualState::OneShot,
    }));
    let w2 = tap_keyboard(&mut state, &cfg, "Win", &mut t, &mut cmds);
    assert!(w2.contains(&AppCommand::KeyScanCode {
        scancode: 0x5B,
        extended: true,
        pressed: false,
    }));
    assert!(w2.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: jis_key_id("Win"),
        state: KeyVisualState::Normal,
    }));

    // Win + normal key 'd': auto-releases Win after 'd' is released.
    let _ = tap_keyboard(&mut state, &cfg, "Win", &mut t, &mut cmds);
    let d_cmds = tap_keyboard(&mut state, &cfg, "d", &mut t, &mut cmds);
    assert!(d_cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x20,
        extended: false,
        pressed: false,
    }));
    assert!(d_cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x5B,
        extended: true,
        pressed: false,
    }));
}
