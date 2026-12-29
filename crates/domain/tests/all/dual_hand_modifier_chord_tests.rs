use crate::common;

use common::{aim_at_keyboard_key, ray_missing_all, single_monitor, wrist_frame};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyVisualState, KeyboardLayout,
    KeyboardLayoutKind, new_command_buffer,
};

fn setup() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut show = ray_missing_all();
    show.toggle_keyboard = true;
    state.tick(&wrist_frame(10, ray_missing_all(), show), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    state.tick(
        &wrist_frame(21, ray_missing_all(), ray_missing_all()),
        &cfg,
        &mut cmds,
    );
    (cfg, state, cmds, 32)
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

fn key_id(label: &str) -> u8 {
    KeyboardLayout::for_kind(KeyboardLayoutKind::Jis)
        .keys()
        .iter()
        .find(|k| k.label == label)
        .expect("key")
        .id
}

fn key_cmd(scancode: u16, extended: bool, pressed: bool) -> AppCommand {
    AppCommand::KeyScanCode {
        scancode,
        extended,
        pressed,
    }
}

fn assert_chord_with_multiple_keys(label: &str, scancode: u16, extended: bool) {
    let (cfg, mut s, mut cmds, mut t) = setup();
    let mod_id = key_id(label);
    let mut left_mod = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, label);
    let mut right_c = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "c");
    let mut right_v = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "v");

    left_mod.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_mod, ray_missing_all());
    assert!(
        cmds.contains(&key_cmd(scancode, extended, true)),
        "{label} DOWN"
    );

    // Right taps 'c' while Left holds modifier -> modifier stays held (no auto-release).
    right_c.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_mod, right_c);
    assert!(cmds.contains(&key_cmd(0x2E, false, true)));
    assert!(
        !cmds.contains(&key_cmd(scancode, extended, false)),
        "{label} early UP"
    );
    right_c.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_mod, right_c);
    assert!(cmds.contains(&key_cmd(0x2E, false, false)));
    assert!(
        !cmds.contains(&key_cmd(scancode, extended, false)),
        "{label} auto-released"
    );

    // Right taps 'v' while Left still holds modifier -> modifier still held.
    right_v.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_mod, right_v);
    right_v.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_mod, right_v);
    assert!(cmds.contains(&key_cmd(0x2F, false, false)));
    assert!(!cmds.contains(&key_cmd(scancode, extended, false)));

    // Left releases modifier -> immediately emits KEYUP and returns to Off/Normal.
    left_mod.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_mod, right_v);
    assert!(
        cmds.contains(&key_cmd(scancode, extended, false)),
        "{label} release UP"
    );
    assert_eq!(s.keyboard.key_visual_state(mod_id), KeyVisualState::Hovered);
    step(
        &mut s,
        &cfg,
        &mut cmds,
        &mut t,
        ray_missing_all(),
        ray_missing_all(),
    );
    assert_eq!(s.keyboard.key_visual_state(mod_id), KeyVisualState::Normal);
}

#[test]
fn all_four_modifiers_support_hold_to_chord_without_sticking() {
    assert_chord_with_multiple_keys("Shift", 0x2A, false);
    assert_chord_with_multiple_keys("Ctrl", 0x1D, false);
    assert_chord_with_multiple_keys("Alt", 0x38, false);
    assert_chord_with_multiple_keys("Win", 0x5B, true);
}

#[test]
fn held_chord_modifier_drifting_off_key_immediately_releases_to_off() {
    let (cfg, mut s, mut cmds, mut t) = setup();
    let ctrl_id = key_id("Ctrl");
    let mut left_ctrl = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "Ctrl");
    let mut right_c = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "c");

    left_ctrl.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_ctrl, right_c);
    right_c.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_ctrl, right_c);
    right_c.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_ctrl, right_c);

    // Left drifts off Ctrl onto empty space while trigger stays held -> immediate KEYUP & Off.
    let mut left_away = ray_missing_all();
    left_away.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_away, right_c);
    assert!(cmds.contains(&key_cmd(0x1D, false, false)));
    assert_eq!(s.keyboard.ctrl.state, StickyState::Off);
    assert_eq!(s.keyboard.key_visual_state(ctrl_id), KeyVisualState::Normal);
}
