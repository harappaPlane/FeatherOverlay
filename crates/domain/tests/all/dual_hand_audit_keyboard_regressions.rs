use crate::common;

use common::{
    aim_at_keyboard_key, ray_aimed_at_desktop, ray_missing_all, single_monitor, wrist_frame,
};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, Hand, HapticKind, InteractionMode,
    KeyboardLayoutKind, new_command_buffer,
};
use glam::Vec2;

fn no_wrist_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.input.haptics_enabled = true;
    cfg.input.haptics_intensity = 0.6;
    cfg.wrist.enabled = false;
    cfg
}

fn step(
    s: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut domain::CommandBuffer,
    t: &mut u64,
    left: ControllerSample,
    right: ControllerSample,
) {
    *t += 11;
    s.tick(&wrist_frame(*t, left, right), cfg, cmds);
}

fn key_cmd(scancode: u16, extended: bool, pressed: bool) -> AppCommand {
    AppCommand::KeyScanCode {
        scancode,
        extended,
        pressed,
    }
}

fn setup_kb(cfg: &AppConfig) -> (AppState, domain::CommandBuffer, u64) {
    let mut s = AppState::new(*cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut s, &mut cmds);
    let mut show = ray_missing_all();
    show.toggle_keyboard = true;
    let mut t = 0_u64;
    step(&mut s, cfg, &mut cmds, &mut t, ray_missing_all(), show);
    let miss = ray_missing_all();
    step(&mut s, cfg, &mut cmds, &mut t, miss, miss);
    (s, cmds, t)
}

#[test]
fn grab_releases_unchorded_held_modifier_symmetrically_and_keeps_unheld_sticky() {
    let cfg = no_wrist_cfg();
    for hold_left in [true, false] {
        let (mut s, mut cmds, mut t) = setup_kb(&cfg);
        let mut mod_ctrl = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "Ctrl");
        mod_ctrl.trigger_value = 0.9;
        let mut grab_dt = ray_aimed_at_desktop(&s, Vec2::new(0.5, 0.5));
        let (l, r) = if hold_left {
            (mod_ctrl, grab_dt)
        } else {
            (grab_dt, mod_ctrl)
        };
        step(&mut s, &cfg, &mut cmds, &mut t, l, r);
        assert_eq!(s.keyboard.ctrl.state, StickyState::OneShot);
        assert!(cmds.contains(&key_cmd(0x1D, false, true)));
        grab_dt.grab_pressed = true;
        let (l, r) = if hold_left {
            (mod_ctrl, grab_dt)
        } else {
            (grab_dt, mod_ctrl)
        };
        step(&mut s, &cfg, &mut cmds, &mut t, l, r);
        assert!(matches!(s.mode, InteractionMode::Grabbing { .. }));
        assert!(cmds.contains(&key_cmd(0x1D, false, false)));
        assert_eq!(s.keyboard.ctrl.state, StickyState::Off);
    }

    // Unheld Sticky OneShot Shift stays OneShot across grab.
    let (mut s, mut cmds, mut t) = setup_kb(&cfg);
    let mut shift = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "Shift");
    let miss = ray_missing_all();
    shift.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, shift, miss);
    shift.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, shift, miss);
    assert_eq!(s.keyboard.shift.state, StickyState::OneShot);
    let mut grab_dt = ray_aimed_at_desktop(&s, Vec2::new(0.5, 0.5));
    grab_dt.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, &mut t, miss, grab_dt);
    assert_eq!(s.keyboard.shift.state, StickyState::OneShot);
    assert!(!cmds.contains(&key_cmd(0x2A, false, false)));
}

#[test]
fn same_modifier_both_hands_never_locks_or_prematurely_releases_win() {
    let cfg = no_wrist_cfg();
    let miss = ray_missing_all();
    let (mut s, mut cmds, mut t) = setup_kb(&cfg);
    let mut shift = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "Shift");
    shift.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, shift, miss);
    step(&mut s, &cfg, &mut cmds, &mut t, shift, shift);
    assert_eq!(s.keyboard.shift.state, StickyState::OneShot);
    assert!(!cmds.contains(&key_cmd(0x2A, false, true)));
    assert!(!cmds.contains(&key_cmd(0x2A, false, false)));
    // Left releases first, Right keeps ownership; releasing Right leaves OneShot (not Locked).
    let mut rel = shift;
    rel.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, rel, shift);
    assert_eq!(s.keyboard.shift.held_by, Some(Hand::Right));
    step(&mut s, &cfg, &mut cmds, &mut t, rel, rel);
    assert_eq!(s.keyboard.shift.state, StickyState::OneShot);

    let (mut s, mut cmds, mut t) = setup_kb(&cfg);
    let mut win = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "Win");
    win.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, win, miss);
    assert!(cmds.contains(&key_cmd(0x5B, true, true)));
    step(&mut s, &cfg, &mut cmds, &mut t, win, win);
    assert!(!cmds.contains(&key_cmd(0x5B, true, false)));
    assert_eq!(s.keyboard.win.state, StickyState::OneShot);
}

#[test]
fn grab_override_same_tick_as_opposite_hand_key_press_emits_no_key_or_haptic() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds, mut t) = setup_kb(&cfg);
    let mut right_dt = ray_aimed_at_desktop(&s, Vec2::new(0.5, 0.5));
    right_dt.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, ray_missing_all(), right_dt);
    assert!(matches!(s.mode, InteractionMode::ClickingOrDragging { .. }));

    right_dt.grab_pressed = true;
    let mut left_a = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "a");
    left_a.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_a, right_dt);
    assert!(matches!(s.mode, InteractionMode::Grabbing { .. }));
    assert!(!cmds.contains(&key_cmd(0x1E, false, true)));
    assert!(!cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Left,
        kind: HapticKind::KeyPress,
    }));
}
