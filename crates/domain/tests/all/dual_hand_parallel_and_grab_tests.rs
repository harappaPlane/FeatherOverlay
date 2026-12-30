use crate::common;

use common::bar_sim::{click_bar, delete_button_uv};
use common::{
    aim_at_keyboard_key, ray_aimed_at_desktop, ray_missing_all, single_monitor, wrist_frame,
};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, Hand, InteractionMode, KeyboardLayoutKind, MouseBtn,
    OverlayId, new_command_buffer,
};
use glam::Vec2;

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

fn key_cmd(scancode: u16, pressed: bool) -> AppCommand {
    AppCommand::KeyScanCode {
        scancode,
        extended: false,
        pressed,
    }
}

#[test]
fn parallel_ctrl_click_and_ctrl_scroll_on_desktop_chord_and_release_cleanly() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let mut left_ctrl = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "Ctrl");
    let mut right_dt = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));

    // Left holds Ctrl while Right clicks Desktop -> Ctrl+Click.
    left_ctrl.trigger_value = 0.9;
    state.tick(&wrist_frame(t, left_ctrl, right_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x1D, true)));

    right_dt.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_ctrl, right_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Left,
        pressed: true,
    }));
    assert!(!cmds.contains(&key_cmd(0x1D, false)));

    right_dt.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_ctrl, right_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Left,
        pressed: false,
    }));
    assert!(!cmds.contains(&key_cmd(0x1D, false)));

    // Release Ctrl -> immediate KEYUP & Off (not stuck OneShot).
    left_ctrl.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_ctrl, right_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x1D, false)));
    assert_eq!(state.keyboard.ctrl.state, StickyState::Off);

    // Hold Shift with Left while Right scrolls Desktop -> chorded on scroll.
    let mut left_shift = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "Shift");
    left_shift.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_shift, right_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x2A, true)));

    right_dt.stick = Vec2::new(0.0, 1.0);
    let mut saw_wheel = false;
    for _ in 0..20 {
        t += 11;
        state.tick(&wrist_frame(t, left_shift, right_dt), &cfg, &mut cmds);
        saw_wheel |= cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MouseWheel { .. }));
        assert!(!cmds.contains(&key_cmd(0x2A, false)));
        if saw_wheel {
            break;
        }
    }
    assert!(saw_wheel, "desktop scroll must fire while Shift is held");

    left_shift.trigger_value = 0.0;
    right_dt.stick = Vec2::ZERO;
    t += 11;
    state.tick(&wrist_frame(t, left_shift, right_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x2A, false)));
    assert_eq!(state.keyboard.shift.state, StickyState::Off);
}

#[test]
fn grabbing_releases_both_hands_keys_and_suppresses_keyboard_until_grab_ends() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    let mut right_s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");

    // Hold 'a' (L) and 's' (R).
    left_a.trigger_value = 0.9;
    right_s.trigger_value = 0.9;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x1E, true)) && cmds.contains(&key_cmd(0x1F, true)));

    // Right grabs Desktop -> both held keyboard keys release immediately.
    let mut right_grab = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    right_grab.grab_pressed = true;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_grab), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            hand: Hand::Right,
            target: OverlayId::Desktop(0),
            ..
        }
    ));
    assert!(cmds.contains(&key_cmd(0x1E, false)));
    assert!(cmds.contains(&key_cmd(0x1F, false)));

    // During grab, re-pulling 'a' with Left is suppressed.
    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_grab), &cfg, &mut cmds);
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_grab), &cfg, &mut cmds);
    assert!(!cmds.contains(&key_cmd(0x1E, true)));

    // Release grab, release and re-pull 'a' -> typing resumes normally.
    right_grab.grab_pressed = false;
    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_grab), &cfg, &mut cmds);
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_grab), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x1E, true)));
}

#[test]
fn hide_layout_switch_and_last_window_delete_release_both_hands_keys() {
    // 1. Keyboard hide.
    let (cfg, mut state, mut cmds, mut t) = setup();
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    let mut right_s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");
    left_a.trigger_value = 0.9;
    right_s.trigger_value = 0.9;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    let mut hide_kb = right_s;
    hide_kb.toggle_keyboard = true;
    t += 11;
    state.tick(&wrist_frame(t, left_a, hide_kb), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    assert!(cmds.contains(&key_cmd(0x1E, false)) && cmds.contains(&key_cmd(0x1F, false)));

    // 2. Layout switch (JIS -> US).
    let (mut cfg, mut state, mut cmds, mut t) = setup();
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    let mut right_s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");
    left_a.trigger_value = 0.9;
    right_s.trigger_value = 0.9;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(0x1E, false)) && cmds.contains(&key_cmd(0x1F, false)));

    // 3. Last window delete via DesktopBar while Left holds 'a'.
    let (cfg, mut state, mut cmds, mut t) = setup();
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    left_a.trigger_value = 0.9;
    state.tick(&wrist_frame(t, left_a, ray_missing_all()), &cfg, &mut cmds);
    let del_cmds = click_bar(&mut state, &cfg, 0, delete_button_uv(), &mut t, &mut cmds);
    assert_eq!(state.window_count(), 0);
    assert!(del_cmds.contains(&key_cmd(0x1E, false)));
}
