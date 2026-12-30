use crate::common;
use crate::common::settings_support::{category_center_uv, find_settings_hit, tap_settings};

use common::{
    aim_at_keyboard_key, frame, ray_missing_all, single_monitor, tap_wrist_button,
    wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::settings::{SettingId, SettingsCategory, SettingsHitTarget};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, KeyboardLayoutKind, KeyboardSize,
    LayoutSpec, OverlayId, WristButtonAction, new_command_buffer,
};

fn show_keyboard(
    state: &mut AppState,
    cfg: &AppConfig,
    t: &mut u64,
    cmds: &mut domain::CommandBuffer,
) {
    *t += 20;
    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(*t, toggle), cfg, cmds);
    assert!(state.keyboard_visible);
}

#[test]
fn external_config_size_change_emits_layout_width_and_releases_held_key() {
    let mut cfg = AppConfig::default();
    (cfg.wrist.enabled, cfg.input.pointer_smoothing) = (false, 0.0);
    (cfg.keyboard.layout, cfg.keyboard.size) = (KeyboardLayoutKind::Jis, KeyboardSize::Compact);

    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut t = 0_u64;
    show_keyboard(&mut state, &cfg, &mut t, &mut cmds);

    // Hold 'a' key before hot-reloading size from Compact -> FullSize.
    let mut hold_a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    hold_a.trigger_value = 0.9;
    t += 20;
    state.tick(&frame(t, hold_a), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1E,
        extended: false,
        pressed: true,
    }));

    cfg.keyboard.size = KeyboardSize::FullSize;
    t += 20;
    state.tick(&frame(t, hold_a), &cfg, &mut cmds);

    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1E,
        extended: false,
        pressed: false,
    }));
    assert!(cmds.contains(&AppCommand::SetKeyboardLayout {
        kind: KeyboardLayoutKind::Jis,
        size: KeyboardSize::FullSize,
    }));
    let expected_w = LayoutSpec::for_preset(KeyboardLayoutKind::Jis, KeyboardSize::FullSize)
        .effective_width_meters(cfg.keyboard.width_meters);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Keyboard,
            width_meters,
        } if (*width_meters - expected_w).abs() < 1e-5
    )));

    // Release trigger and verify FullSize-only key 'F1' can be hit accurately.
    hold_a.trigger_value = 0.0;
    t += 20;
    state.tick(&frame(t, hold_a), &cfg, &mut cmds);

    let mut on_f1 = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "F1");
    on_f1.trigger_value = 0.9;
    t += 20;
    state.tick(&frame(t, on_f1), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x3B,
        extended: false,
        pressed: true,
    }));
}

#[test]
fn settings_keyboard_size_segments_update_width_and_cover_all_sizes() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    cfg.keyboard.size = KeyboardSize::Compact;

    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;

    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(state.keyboard_visible);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    tap_settings(
        &mut state,
        &cfg,
        left,
        &mut t,
        &mut cmds,
        category_center_uv(SettingsCategory::Keyboard),
    );
    assert_eq!(state.settings.active_category, SettingsCategory::Keyboard);

    let expected_sizes = [
        KeyboardSize::FullSize,
        KeyboardSize::Minimum,
        KeyboardSize::Compact,
    ];
    for (i, idx) in [2_u8, 0, 1].into_iter().enumerate() {
        let uv = find_settings_hit(
            &state.settings,
            &state.config,
            state.monitor_layout.monitors.len(),
            |hit| hit == SettingsHitTarget::Segment(SettingId::KeyboardSize, idx),
        )
        .expect("keyboard size segment");
        let recorded = tap_settings(&mut state, &cfg, left, &mut t, &mut cmds, uv);
        let new_size = state.effective_config().keyboard.size;
        assert_eq!(new_size, expected_sizes[i]);

        assert!(recorded.contains(&AppCommand::SaveConfigAsync));
        assert!(recorded.contains(&AppCommand::SetKeyboardLayout {
            kind: KeyboardLayoutKind::Us,
            size: new_size,
        }));
        let expected_w = LayoutSpec::for_preset(KeyboardLayoutKind::Us, new_size)
            .effective_width_meters(cfg.keyboard.width_meters);
        assert!(recorded.iter().any(|c| matches!(
            c,
            AppCommand::SetOverlayWidth {
                target: OverlayId::Keyboard,
                width_meters,
            } if (*width_meters - expected_w).abs() < 1e-5
        )));
    }
}

#[test]
fn raycast_uses_active_size_aspect_ratio_and_width_for_all_presets() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;

    for kind in [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us] {
        for size in [
            KeyboardSize::Minimum,
            KeyboardSize::Compact,
            KeyboardSize::FullSize,
        ] {
            cfg.keyboard.layout = kind;
            cfg.keyboard.size = size;
            let mut state = AppState::new(cfg, single_monitor());
            let mut cmds = new_command_buffer();
            common::ensure_window_zero(&mut state, &mut cmds);
            let mut t = 0_u64;
            show_keyboard(&mut state, &cfg, &mut t, &mut cmds);

            // Top row ('1') and bottom row ('Space' / 'Win') must both hit accurately.
            for (label, expected_scancode, expected_ext) in
                [("1", 0x02_u16, false), ("Win", 0x5B_u16, true)]
            {
                let mut aim = aim_at_keyboard_key(&state, kind, label);
                aim.trigger_value = 0.9;
                t += 20;
                state.tick(&frame(t, aim), &cfg, &mut cmds);
                assert!(
                    cmds.contains(&AppCommand::KeyScanCode {
                        scancode: expected_scancode,
                        extended: expected_ext,
                        pressed: true,
                    }),
                    "{kind:?}/{size:?} failed to hit {label:?}"
                );

                aim.trigger_value = 0.0;
                t += 20;
                state.tick(&frame(t, aim), &cfg, &mut cmds);
            }
        }
    }
}
