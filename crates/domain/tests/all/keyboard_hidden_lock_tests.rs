use crate::common;

use common::{frame, ray_missing_all, single_monitor};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, KeyboardLayoutKind,
    KeyboardLockStates, KeyboardSize, new_command_buffer,
};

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

fn count_full_redraw(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, AppCommand::RedrawKeyboardFull))
        .count()
}

#[test]
fn hidden_lock_changes_update_state_without_redraw_and_showing_emits_full_redraw() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    cfg.keyboard.size = KeyboardSize::FullSize;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    assert!(!state.keyboard_visible);

    let all_locked = locks(true, true, true);
    state.tick(&frame_with_locks(10, all_locked), &cfg, &mut cmds);
    assert!(state.keyboard.os_locks.caps_lock);
    assert!(state.keyboard.os_locks.num_lock);
    assert!(state.keyboard.os_locks.scroll_lock);
    assert_eq!(count_full_redraw(&cmds), 0);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::RedrawKeyboardKey { .. }))
    );

    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    let mut show = frame(20, toggle);
    show.keyboard_locks = all_locked;
    state.tick(&show, &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    assert!(state.keyboard.os_locks.caps_lock);
    assert!(state.keyboard.os_locks.num_lock);
    assert!(state.keyboard.os_locks.scroll_lock);
    assert!(
        count_full_redraw(&cmds) >= 1,
        "showing keyboard must emit RedrawKeyboardFull"
    );

    state.tick(&frame_with_locks(30, all_locked), &cfg, &mut cmds);
    assert_eq!(count_full_redraw(&cmds), 0);
}
