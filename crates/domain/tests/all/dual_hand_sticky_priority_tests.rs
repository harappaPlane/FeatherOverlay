use crate::common;

use common::{aim_at_keyboard_key, ray_missing_all, single_monitor, wrist_frame};
use domain::state::keyboard::StickyState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyVisualState, KeyboardLayout,
    KeyboardLayoutKind, new_command_buffer,
};

fn key_id(label: &str) -> u8 {
    KeyboardLayout::for_kind(KeyboardLayoutKind::Jis)
        .keys()
        .iter()
        .find(|k| k.label == label)
        .expect("key")
        .id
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

#[test]
fn standalone_tap_preserves_sticky_cycle_and_visual_priority() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut s = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut s, &mut cmds);
    let mut t = 0_u64;
    let mut show = ray_missing_all();
    show.toggle_keyboard = true;
    step(&mut s, &cfg, &mut cmds, &mut t, ray_missing_all(), show);
    step(
        &mut s,
        &cfg,
        &mut cmds,
        &mut t,
        ray_missing_all(),
        ray_missing_all(),
    );

    let shift_id = key_id("Shift");
    let mut left_shift = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "Shift");
    let right_shift = left_shift;
    let miss = ray_missing_all();

    // Tap 1: Off -> OneShot.
    left_shift.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_shift, miss);
    left_shift.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_shift, miss);
    assert_eq!(s.keyboard.shift.state, StickyState::OneShot);
    assert_eq!(
        s.keyboard.key_visual_state(shift_id),
        KeyVisualState::OneShot
    );

    // Opposite hand hovering an active OneShot modifier still renders OneShot (OneShot > Hovered).
    step(&mut s, &cfg, &mut cmds, &mut t, miss, right_shift);
    assert_eq!(
        s.keyboard.key_visual_state(shift_id),
        KeyVisualState::OneShot
    );

    // Tap 2: OneShot -> Locked.
    left_shift.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_shift, miss);
    left_shift.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_shift, miss);
    assert_eq!(s.keyboard.shift.state, StickyState::Locked);
    assert_eq!(
        s.keyboard.key_visual_state(shift_id),
        KeyVisualState::Locked
    );

    // Tap 3: Locked -> Off with KEYUP emitted on the press edge.
    left_shift.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_shift, miss);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x2A,
        extended: false,
        pressed: false,
    }));
    assert_eq!(s.keyboard.shift.state, StickyState::Off);
    left_shift.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_shift, miss);
    assert_eq!(s.keyboard.shift.state, StickyState::Off);
}
