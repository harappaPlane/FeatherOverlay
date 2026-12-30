use crate::common;

use common::{aim_at_keyboard_key, frame, single_monitor};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyboardLayoutKind, KeyboardSize,
    new_command_buffer,
};

type KeyEvent = (u16, bool, bool);

fn setup() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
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

fn tap_key(
    state: &mut AppState,
    cfg: &AppConfig,
    label: &str,
    t: &mut u64,
    cmds: &mut domain::CommandBuffer,
) -> (Vec<AppCommand>, Vec<AppCommand>) {
    let mut c = aim_at_keyboard_key(state, cfg.keyboard.layout, label);
    c.trigger_value = 0.9;
    *t += 10;
    state.tick(&frame(*t, c), cfg, cmds);
    let press = cmds.clone();
    c.trigger_value = 0.0;
    *t += 10;
    state.tick(&frame(*t, c), cfg, cmds);
    let release = cmds.clone();
    (press, release)
}

fn scan_codes(cmds: &[AppCommand]) -> Vec<KeyEvent> {
    cmds.iter()
        .filter_map(|c| match *c {
            AppCommand::KeyScanCode {
                scancode,
                extended,
                pressed,
            } => Some((scancode, extended, pressed)),
            _ => None,
        })
        .collect()
}

#[test]
fn shortcut_copy_and_paste_wrap_ctrl_when_ctrl_off() {
    for (label, code) in [("Copy", 0x2E_u16), ("Paste", 0x2F)] {
        let (cfg, mut state, mut cmds, mut t) = setup();
        let (press, release) = tap_key(&mut state, &cfg, label, &mut t, &mut cmds);
        let mut all = scan_codes(&press);
        all.extend(scan_codes(&release));
        assert_eq!(
            all,
            vec![
                (0x1D, false, true),
                (code, false, true),
                (code, false, false),
                (0x1D, false, false),
            ],
            "{label} with Ctrl Off must emit Ctrl down, key down/up, Ctrl up"
        );
        assert_eq!(state.keyboard.ctrl.state, StickyState::Off);
    }
}

#[test]
fn oneshot_ctrl_shortcut_omits_ctrl_wrap_and_releases_after_key() {
    for (label, code) in [("Copy", 0x2E_u16), ("Paste", 0x2F)] {
        let (cfg, mut state, mut cmds, mut t) = setup();
        let _ = tap_key(&mut state, &cfg, "Ctrl", &mut t, &mut cmds);
        assert_eq!(state.keyboard.ctrl.state, StickyState::OneShot);

        let (press, release) = tap_key(&mut state, &cfg, label, &mut t, &mut cmds);
        assert_eq!(
            scan_codes(&press),
            vec![(code, false, true), (code, false, false)],
            "{label} with OneShot Ctrl must not emit extra Ctrl down/up"
        );
        assert_eq!(
            scan_codes(&release),
            vec![(0x1D, false, false)],
            "release must auto-release OneShot Ctrl after {label}"
        );
        assert_eq!(state.keyboard.ctrl.state, StickyState::Off);
    }
}

#[test]
fn locked_ctrl_shortcut_does_not_emit_ctrl_and_stays_locked() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let _ = tap_key(&mut state, &cfg, "Ctrl", &mut t, &mut cmds);
    let _ = tap_key(&mut state, &cfg, "Ctrl", &mut t, &mut cmds);
    assert_eq!(state.keyboard.ctrl.state, StickyState::Locked);

    for (label, code) in [("Copy", 0x2E_u16), ("Paste", 0x2F)] {
        let (press, release) = tap_key(&mut state, &cfg, label, &mut t, &mut cmds);
        assert_eq!(
            scan_codes(&press),
            vec![(code, false, true), (code, false, false)],
            "{label} with Locked Ctrl must not emit Ctrl down/up"
        );
        assert!(
            scan_codes(&release).is_empty(),
            "{label} release must not emit Ctrl or key-up when Ctrl is Locked"
        );
        assert_eq!(state.keyboard.ctrl.state, StickyState::Locked);
    }
}

#[test]
fn hiding_keyboard_after_shortcut_taps_emits_no_extra_copy_or_paste_key_up() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    for label in ["Copy", "Paste"] {
        let _ = tap_key(&mut state, &cfg, label, &mut t, &mut cmds);
    }
    assert!(state.keyboard.pressed_keys[1].is_none());

    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    t += 10;
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    let after_hide = scan_codes(&cmds);
    for code in [0x2E_u16, 0x2F] {
        assert!(
            !after_hide.iter().any(|(sc, _, _)| *sc == code),
            "release_all must not emit extra key-up for {code:#x}: {after_hide:?}"
        );
    }
}
