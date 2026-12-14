mod common;

use common::{aim_at_keyboard_key, frame, single_monitor, tap_keyboard};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, InteractionMode, KeyVisualState,
    KeyboardLayoutKind, new_command_buffer,
};

#[test]
fn sticky_modifiers_oneshot_locked_and_safe_release() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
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
        key_idx: 62,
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
        key_idx: 76,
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
fn us_ime_toggle_expansion_and_overlay_hide_releases_all() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut t = 0_u64;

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
    t += 10;
    state.tick(&frame(t, ControllerSample::default()), &cfg, &mut cmds);

    // Alt Off: IME expands to Alt DOWN, 0x29 DOWN, 0x29 UP, Alt UP
    let c1 = tap_keyboard(&mut state, &cfg, "IME", &mut t, &mut cmds);
    let seq1: Vec<_> = c1
        .iter()
        .filter(|x| matches!(x, AppCommand::KeyScanCode { .. }))
        .copied()
        .collect();
    assert_eq!(
        seq1,
        vec![
            AppCommand::KeyScanCode {
                scancode: 0x38,
                extended: false,
                pressed: true,
            },
            AppCommand::KeyScanCode {
                scancode: 0x29,
                extended: false,
                pressed: true,
            },
            AppCommand::KeyScanCode {
                scancode: 0x29,
                extended: false,
                pressed: false,
            },
            AppCommand::KeyScanCode {
                scancode: 0x38,
                extended: false,
                pressed: false,
            },
        ]
    );

    // Alt already OneShot: IME emits only 0x29 DOWN/UP, then auto-releases Alt
    tap_keyboard(&mut state, &cfg, "Alt", &mut t, &mut cmds);
    let c2 = tap_keyboard(&mut state, &cfg, "IME", &mut t, &mut cmds);
    let seq2: Vec<_> = c2
        .iter()
        .filter(|x| matches!(x, AppCommand::KeyScanCode { .. }))
        .copied()
        .collect();
    assert_eq!(
        seq2,
        vec![
            AppCommand::KeyScanCode {
                scancode: 0x29,
                extended: false,
                pressed: true,
            },
            AppCommand::KeyScanCode {
                scancode: 0x29,
                extended: false,
                pressed: false,
            },
            AppCommand::KeyScanCode {
                scancode: 0x38,
                extended: false,
                pressed: false,
            },
        ]
    );

    // Hold 'q' and hide whole overlay -> emits key up, ReleaseAllInputs, Hidden
    let mut q = aim_at_keyboard_key(&state, KeyboardLayoutKind::Us, "q");
    q.trigger_value = 0.9;
    t += 10;
    state.tick(&frame(t, q), &cfg, &mut cmds);
    q.toggle_overlay = true;
    t += 10;
    state.tick(&frame(t, q), &cfg, &mut cmds);
    assert_eq!(state.mode, InteractionMode::Hidden);
    assert!(cmds.contains(&AppCommand::ReleaseAllInputs));
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x10,
        extended: false,
        pressed: false,
    }));
}
