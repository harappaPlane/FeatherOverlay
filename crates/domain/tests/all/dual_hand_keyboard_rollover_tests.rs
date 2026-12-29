use crate::common;

use common::{
    aim_at_keyboard_key, ray_aimed_at_desktop, ray_missing_all, single_monitor, wrist_frame,
};
use domain::{
    AppCommand, AppConfig, AppState, Hand, HapticKind, KeyVisualState, KeyboardLayout,
    KeyboardLayoutKind, new_command_buffer,
};
use glam::Vec2;

const SC_A: u16 = 0x1E;
const SC_S: u16 = 0x1F;

fn setup() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.input.haptics_enabled = true;
    cfg.input.haptics_intensity = 0.6;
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

#[test]
fn non_active_hand_types_on_first_press_without_stealing_active_hand() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let right_dt = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    state.tick(
        &wrist_frame(t, ray_missing_all(), right_dt),
        &cfg,
        &mut cmds,
    );
    assert_eq!(state.active_hand, Hand::Right);

    // Non-active Left presses 'a' on the very first trigger pull.
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_dt), &cfg, &mut cmds);
    assert_eq!(
        state.active_hand,
        Hand::Right,
        "keyboard must not steal active_hand"
    );
    assert!(cmds.contains(&key_cmd(SC_A, true)));
    assert!(cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Left,
        kind: HapticKind::KeyPress,
    }));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::TriggerHaptic {
            hand: Hand::Right,
            kind: HapticKind::KeyPress,
        }
    )));

    // Release Left trigger on keyboard before pulling trigger on Desktop to switch active_hand.
    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_dt), &cfg, &mut cmds);

    // Reverse: Left becomes active on Desktop, Right immediately types 's'.
    let mut left_dt = ray_aimed_at_desktop(&state, Vec2::new(0.3, 0.5));
    left_dt.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_dt, ray_missing_all()), &cfg, &mut cmds);
    assert_eq!(state.active_hand, Hand::Left);
    left_dt.trigger_value = 0.0;
    let mut right_s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");
    right_s.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_dt, right_s), &cfg, &mut cmds);
    assert_eq!(state.active_hand, Hand::Left);
    assert!(cmds.contains(&key_cmd(SC_S, true)));
    assert!(cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Right,
        kind: HapticKind::KeyPress,
    }));
}

#[test]
fn two_hand_rollover_supports_lifo_fifo_and_per_hand_hover_haptics() {
    let (cfg, mut state, mut cmds, mut t) = setup();
    let (a_id, s_id) = (key_id("a"), key_id("s"));
    let mut left_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    let mut right_s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");

    // Hover both keys independently -> HoverTick fires on each hand.
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Left,
        kind: HapticKind::KeyboardHoverTick,
    }));
    assert!(cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Right,
        kind: HapticKind::KeyboardHoverTick,
    }));
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Hovered
    );
    assert_eq!(
        state.keyboard.key_visual_state(s_id),
        KeyVisualState::Hovered
    );

    // FIFO: press A (L), press S (R), release A (L), release S (R).
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(SC_A, true)));
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Pressed
    );

    right_s.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(SC_S, true)));
    assert!(!cmds.contains(&key_cmd(SC_A, false)));
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Pressed
    );
    assert_eq!(
        state.keyboard.key_visual_state(s_id),
        KeyVisualState::Pressed
    );

    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(SC_A, false)));
    assert!(!cmds.contains(&key_cmd(SC_S, false)));
    assert_eq!(
        state.keyboard.key_visual_state(s_id),
        KeyVisualState::Pressed
    );

    right_s.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(SC_S, false)));

    // LIFO: press A (L), press S (R), release S (R), release A (L).
    left_a.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    right_s.trigger_value = 0.9;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    right_s.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(SC_S, false)));
    assert!(!cmds.contains(&key_cmd(SC_A, false)));
    left_a.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left_a, right_s), &cfg, &mut cmds);
    assert!(cmds.contains(&key_cmd(SC_A, false)));
}
