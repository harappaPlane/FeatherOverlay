use crate::common;
use crate::common::settings_support::{
    aim_at_settings, category_center_uv, find_settings_hit, settings_tick, tap_settings,
};

use common::{
    aim_at_keyboard_key, frame, ray_aimed_at_desktop, ray_missing_all, single_monitor,
    tap_wrist_button, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::settings::{SettingId, SettingsCategory, SettingsHitTarget};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, Hand, InteractionMode, KeyboardLayout,
    KeyboardLayoutKind, KeyboardSize, MouseBtn, OverlayId, WristButtonAction, new_command_buffer,
};
use glam::Vec2;

#[test]
fn held_trigger_entry_prevents_misfire_on_desktop_and_keyboard() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    // Pull trigger in empty space, then aim at desktop while still held -> no click
    let mut away = ray_missing_all();
    away.trigger_value = 0.9;
    state.tick(&frame(10, away), &cfg, &mut cmds);

    let mut on_dt = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    on_dt.trigger_value = 0.9;
    state.tick(&frame(20, on_dt), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::Hovering {
            target: OverlayId::Desktop(0),
            ..
        }
    ));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MouseButton { .. }))
    );

    // Dropping only to 0.65 (above release 0.60) and re-pulling still does not click
    on_dt.trigger_value = 0.65;
    state.tick(&frame(30, on_dt), &cfg, &mut cmds);
    on_dt.trigger_value = 0.9;
    state.tick(&frame(40, on_dt), &cfg, &mut cmds);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MouseButton { .. }))
    );

    // Releasing <= 0.60 and re-pulling >= 0.80 clicks normally
    on_dt.trigger_value = 0.60;
    state.tick(&frame(50, on_dt), &cfg, &mut cmds);
    on_dt.trigger_value = 0.85;
    state.tick(&frame(60, on_dt), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Left,
        pressed: true,
    }));

    // Release and open keyboard
    on_dt.trigger_value = 0.0;
    on_dt.toggle_keyboard = true;
    state.tick(&frame(70, on_dt), &cfg, &mut cmds);
    assert!(state.keyboard_visible);

    // Pull trigger in empty space, then enter keyboard key 'a' while held -> no key press
    state.tick(&frame(80, away), &cfg, &mut cmds);
    let mut on_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    on_a.trigger_value = 0.9;
    state.tick(&frame(90, on_a), &cfg, &mut cmds);
    assert!(state.keyboard.hovered_keys[1].is_some());
    assert!(state.keyboard.pressed_keys == [None, None]);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::KeyScanCode { .. }))
    );

    // Release and re-pull on 'a' -> presses 'a' normally
    on_a.trigger_value = 0.0;
    state.tick(&frame(100, on_a), &cfg, &mut cmds);
    on_a.trigger_value = 0.9;
    state.tick(&frame(110, on_a), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1E,
        extended: false,
        pressed: true,
    }));
}

#[test]
fn settings_keyboard_layout_switch_jis_to_us_releases_ime_toggle() {
    let mut cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;

    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    assert!(state.settings.visible);

    // Held JIS ImeToggle (0x29) before settings KeyboardLayout JIS -> US.
    let jis_ime = KeyboardLayout::for_kind(KeyboardLayoutKind::Jis)
        .keys()
        .iter()
        .find(|k| k.label == "半/全")
        .expect("JIS IME key");
    tap_settings(
        &mut state,
        &cfg,
        left,
        &mut t,
        &mut cmds,
        category_center_uv(SettingsCategory::Keyboard),
    );
    let us_uv = find_settings_hit(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        |hit| hit == SettingsHitTarget::Segment(SettingId::KeyboardLayout, 1),
    )
    .expect("US layout segment");
    let mut segment = aim_at_settings(&state, us_uv);
    segment.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, segment, &mut t);
    state
        .keyboard
        .press_key_for_hand(Hand::Right, jis_ime, KeyboardLayoutKind::Jis, &mut cmds);
    segment.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, segment, &mut t);
    let toggle_cmds = cmds.clone();
    assert_eq!(
        state.effective_config().keyboard.layout,
        KeyboardLayoutKind::Us
    );
    assert!(state.keyboard.pressed_keys == [None, None]);
    assert!(toggle_cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x29,
        extended: false,
        pressed: false,
    }));
    assert!(toggle_cmds.contains(&AppCommand::SetKeyboardLayout {
        kind: KeyboardLayoutKind::Us,
        size: KeyboardSize::Compact,
    }));

    // Also verify external hot-reload JIS -> US while physically holding JIS IME key
    cfg.wrist.enabled = false;
    cfg.keyboard.layout = KeyboardLayoutKind::Jis;
    let mut s2 = AppState::new(cfg, single_monitor());
    common::ensure_window_zero(&mut s2, &mut cmds);
    let show_kb = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    s2.tick(&frame(0, show_kb), &cfg, &mut cmds);
    let mut hold_ime = aim_at_keyboard_key(&s2, KeyboardLayoutKind::Jis, "半/全");
    hold_ime.trigger_value = 0.9;
    s2.tick(&frame(20, hold_ime), &cfg, &mut cmds);
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    s2.tick(&frame(40, hold_ime), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x29,
        extended: false,
        pressed: false,
    }));
    assert!(cmds.contains(&AppCommand::SetKeyboardLayout {
        kind: KeyboardLayoutKind::Us,
        size: KeyboardSize::Compact,
    }));
}
