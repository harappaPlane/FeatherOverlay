use crate::common;

use common::{aim_at_keyboard_key, ray_missing_all, single_monitor, wrist_frame};
use domain::{
    AppCommand, AppConfig, AppState, KeyVisualState, KeyboardLayout, KeyboardLayoutKind,
    new_command_buffer,
};

const SC_A: u16 = 0x1E;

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

fn key_id(label: &str) -> u8 {
    KeyboardLayout::for_kind(KeyboardLayoutKind::Jis)
        .keys()
        .iter()
        .find(|k| k.label == label)
        .expect("key")
        .id
}

fn key_cmd(scancode: u16, pressed: bool) -> AppCommand {
    AppCommand::KeyScanCode {
        scancode,
        extended: false,
        pressed,
    }
}

fn count_cmd(cmds: &[AppCommand], target: AppCommand) -> usize {
    cmds.iter().filter(|c| **c == target).count()
}

#[test]
fn same_key_simultaneous_press_dedups_keydown_and_waits_for_both_releases() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let a_id = key_id("a");
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    let mut right_a = left_a;

    // Left presses 'a'.
    left_a.trigger_value = 0.9;
    state.tick(&wrist_frame(t, left_a, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, true)), 1);
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Pressed
    );

    // Right presses the same 'a' -> NO duplicate KEYDOWN.
    right_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, true)), 0);
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Pressed
    );

    // Left slides off onto 's' while Right still holds 'a' -> NO KEYUP for 'a'.
    let mut left_s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");
    left_s.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_s, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, false)), 0);
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Pressed
    );

    // Right releases 'a' -> NOW emit single KEYUP for 'a'.
    right_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_s, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, false)), 1);
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Hovered
    );

    // Reverse same-key: Right holds 'a', Left holds 'a', Right releases first (no KEYUP), then Left.
    right_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_s, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, true)), 1);
    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_a), &cfg, &mut cmds);
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, true)), 0);
    right_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, false)), 0);
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Pressed
    );
    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_a), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, false)), 1);

    // Held-trigger entry onto keyboard key must NOT fire.
    let mut away = ray_missing_all();
    away.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, away, ray_missing_all()), &cfg, &mut cmds);
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, ray_missing_all()), &cfg, &mut cmds);
    assert_eq!(count_cmd(&cmds, key_cmd(SC_A, true)), 0);
}
