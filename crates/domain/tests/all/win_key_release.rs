use crate::common;

use common::bar_sim::{click_bar, delete_button_uv};
use common::{frame, single_monitor, tap_keyboard};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyboardLayoutKind, new_command_buffer,
};

const WIN_UP: AppCommand = AppCommand::KeyScanCode {
    scancode: 0x5B,
    extended: true,
    pressed: false,
};

fn setup_keyboard_with_win_oneshot() -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut t = 0_u64;

    let mut toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    toggle.toggle_keyboard = false;
    t += 10;
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    assert!(state.keyboard_visible);

    let win_cmds = tap_keyboard(&mut state, &cfg, "Win", &mut t, &mut cmds);
    assert!(win_cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x5B,
        extended: true,
        pressed: true,
    }));
    (cfg, state, cmds, t)
}

#[test]
fn win_oneshot_released_on_keyboard_hide_and_desktop_hide() {
    // 1. Hiding keyboard releases OneShot Win.
    let (cfg, mut state, mut cmds, mut t) = setup_keyboard_with_win_oneshot();
    t += 10;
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
    assert!(!state.keyboard_visible);
    assert!(cmds.contains(&WIN_UP), "keyboard hide must release Win");

    // 2. Hiding desktop releases OneShot Win.
    let (cfg, mut state, mut cmds, mut t) = setup_keyboard_with_win_oneshot();
    t += 10;
    state.tick(
        &frame(
            t,
            ControllerSample {
                valid: true,
                toggle_overlay: true,
                ..Default::default()
            },
        ),
        &cfg,
        &mut cmds,
    );
    assert!(!state.desktop_visible);
    assert!(cmds.contains(&WIN_UP), "desktop hide must release Win");
}

#[test]
fn win_oneshot_released_on_last_window_delete_and_layout_switch() {
    // 1. Deleting the last desktop window via DesktopBar closes keyboard and releases OneShot Win.
    let (cfg, mut state, mut cmds, mut t) = setup_keyboard_with_win_oneshot();
    let del_cmds = click_bar(&mut state, &cfg, 0, delete_button_uv(), &mut t, &mut cmds);
    assert_eq!(state.window_count(), 0);
    assert!(!state.keyboard_visible);
    assert!(
        del_cmds.contains(&WIN_UP),
        "last window delete must release Win"
    );

    // 2. Switching keyboard layout (JIS -> US) releases OneShot Win.
    let (mut cfg, mut state, mut cmds, mut t) = setup_keyboard_with_win_oneshot();
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    t += 10;
    state.tick(
        &frame(
            t,
            ControllerSample {
                valid: true,
                ..Default::default()
            },
        ),
        &cfg,
        &mut cmds,
    );
    assert!(cmds.contains(&WIN_UP), "layout switch must release Win");
}
