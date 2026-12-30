use crate::common;

use common::{aim_at_keyboard_key, frame, single_monitor, tap_keyboard};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, InteractionMode, KeyboardLayoutKind,
    new_command_buffer,
};

#[test]
fn us_ime_toggle_expansion_and_overlay_hide_releases_all() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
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
