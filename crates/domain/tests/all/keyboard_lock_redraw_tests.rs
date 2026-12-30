use crate::common;

use common::{frame, ray_missing_all, single_monitor};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, KeyVisualState, KeyboardLayout,
    KeyboardLayoutKind, KeyboardLockStates, KeyboardSize, LockKey, new_command_buffer,
};

fn setup_full_visible() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.keyboard.layout = KeyboardLayoutKind::Jis;
    cfg.keyboard.size = KeyboardSize::FullSize;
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

fn locks(caps_lock: bool, num_lock: bool, scroll_lock: bool) -> KeyboardLockStates {
    KeyboardLockStates {
        caps_lock,
        num_lock,
        scroll_lock,
    }
}

fn frame_with_locks(now_ms: u64, keyboard_locks: KeyboardLockStates) -> FrameInput {
    let mut input = frame(now_ms, ray_missing_all());
    input.keyboard_locks = keyboard_locks;
    input
}

fn tick_locks(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut domain::CommandBuffer,
    t: &mut u64,
    state_locks: KeyboardLockStates,
) {
    *t += 10;
    let input = frame_with_locks(*t, state_locks);
    state.tick(&input, cfg, cmds);
}

fn count_full_redraw(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, AppCommand::RedrawKeyboardFull))
        .count()
}

fn key_redraws(cmds: &[AppCommand], key_idx: u8) -> Vec<KeyVisualState> {
    cmds.iter()
        .filter_map(|c| match *c {
            AppCommand::RedrawKeyboardKey {
                key_idx: idx,
                state,
            } if idx == key_idx => Some(state),
            _ => None,
        })
        .collect()
}

fn lock_key_id(layout: &KeyboardLayout, lock: LockKey) -> u8 {
    layout
        .keys()
        .iter()
        .find(|k| k.kind == domain::KeyKind::Lock(lock))
        .unwrap_or_else(|| panic!("missing lock key {lock:?}"))
        .id
}

#[test]
fn caps_lock_toggle_while_visible_emits_full_redraw_only_on_change() {
    let (cfg, mut state, mut cmds, mut t) = setup_full_visible();

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(true, false, false),
    );
    assert!(state.keyboard.os_locks.caps_lock);
    assert_eq!(count_full_redraw(&cmds), 1);

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(true, false, false),
    );
    assert_eq!(
        count_full_redraw(&cmds),
        0,
        "unchanged caps lock must not emit redundant full redraw"
    );

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(false, false, false),
    );
    assert!(!state.keyboard.os_locks.caps_lock);
    assert_eq!(count_full_redraw(&cmds), 1);
}

#[test]
fn num_and_scroll_lock_toggle_emit_toggle_active_and_normal_key_redraws() {
    let (cfg, mut state, mut cmds, mut t) = setup_full_visible();
    let layout = KeyboardLayout::for_preset(cfg.keyboard.layout, cfg.keyboard.size);
    let num_id = lock_key_id(&layout, LockKey::NumLock);
    let scroll_id = lock_key_id(&layout, LockKey::ScrollLock);

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(false, true, false),
    );
    assert!(state.keyboard.os_locks.num_lock && !state.keyboard.os_locks.scroll_lock);
    assert_eq!(key_redraws(&cmds, num_id), [KeyVisualState::ToggleActive]);
    assert!(key_redraws(&cmds, scroll_id).is_empty());
    assert_eq!(count_full_redraw(&cmds), 0);

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(false, true, false),
    );
    assert!(key_redraws(&cmds, num_id).is_empty());

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(false, true, true),
    );
    assert!(state.keyboard.os_locks.scroll_lock);
    assert!(key_redraws(&cmds, num_id).is_empty());
    assert_eq!(
        key_redraws(&cmds, scroll_id),
        [KeyVisualState::ToggleActive]
    );
    assert_eq!(count_full_redraw(&cmds), 0);

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(false, false, true),
    );
    assert!(!state.keyboard.os_locks.num_lock);
    assert_eq!(key_redraws(&cmds, num_id), [KeyVisualState::Normal]);
    assert!(key_redraws(&cmds, scroll_id).is_empty());
    assert_eq!(count_full_redraw(&cmds), 0);

    tick_locks(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        locks(false, false, false),
    );
    assert!(!state.keyboard.os_locks.scroll_lock);
    assert_eq!(key_redraws(&cmds, scroll_id), [KeyVisualState::Normal]);
    assert_eq!(count_full_redraw(&cmds), 0);
}

#[test]
fn releasing_active_lock_key_while_hovering_keeps_toggle_active() {
    let (cfg, mut state, mut cmds, mut t) = setup_full_visible();
    let layout = KeyboardLayout::for_preset(cfg.keyboard.layout, cfg.keyboard.size);
    let num_id = lock_key_id(&layout, LockKey::NumLock);
    let active_locks = locks(false, true, false);
    tick_locks(&mut state, &cfg, &mut cmds, &mut t, active_locks);

    let mut aim = common::aim_at_keyboard_key(&state, cfg.keyboard.layout, "NUM LK");
    t += 10;
    state.tick(&frame_with_ctrl(t, aim, active_locks), &cfg, &mut cmds);
    assert_eq!(state.keyboard.hovered_keys[1], Some(num_id));

    aim.trigger_value = 0.9;
    t += 10;
    state.tick(&frame_with_ctrl(t, aim, active_locks), &cfg, &mut cmds);
    assert_eq!(key_redraws(&cmds, num_id), [KeyVisualState::Pressed]);

    aim.trigger_value = 0.0;
    t += 10;
    state.tick(&frame_with_ctrl(t, aim, active_locks), &cfg, &mut cmds);
    assert_eq!(state.keyboard.hovered_keys[1], Some(num_id));
    assert_eq!(key_redraws(&cmds, num_id), [KeyVisualState::ToggleActive]);
}

fn frame_with_ctrl(
    now_ms: u64,
    right: ControllerSample,
    keyboard_locks: KeyboardLockStates,
) -> FrameInput {
    let mut input = frame(now_ms, right);
    input.keyboard_locks = keyboard_locks;
    input
}
