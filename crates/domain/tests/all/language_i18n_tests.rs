use crate::common;
use crate::common::settings_support::{find_settings_hit, tap_settings};

use common::language_wire::{language_wire, parse_language_wire, parse_ui_language_table};
use common::{
    ensure_window_zero, ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::settings::{SettingId, SettingsCategory, SettingsHitTarget, apply_setting_segment};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, Language, UiConfig, WristButtonAction,
    new_command_buffer,
};
use glam::Affine3A;

fn two_visible_windows(cfg: AppConfig) -> (AppState, CommandBuffer) {
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    ensure_window_zero(&mut state, &mut cmds);
    assert!(state.add_window(Affine3A::IDENTITY, &mut cmds).is_some());
    (state, cmds)
}

fn save_count(cmds: &CommandBuffer) -> usize {
    cmds.iter()
        .filter(|c| **c == AppCommand::SaveConfigAsync)
        .count()
}

#[test]
fn language_defaults_toggle_codes_and_toml_serde_round_trip() {
    assert_eq!(Language::default(), Language::Ja);
    assert_eq!(Language::Ja.toggle(), Language::En);
    assert_eq!(Language::En.toggle(), Language::Ja);
    assert_eq!((Language::Ja.code(), Language::En.code()), ("ja", "en"));
    assert_eq!(AppConfig::default().ui.language, Language::Ja);
    assert_eq!(AppConfig::default().validate(), Ok(()));
    for lang in [Language::Ja, Language::En] {
        let wire = language_wire(lang);
        assert_eq!(
            (wire.as_str(), parse_language_wire(&wire)),
            (lang.code(), Some(lang))
        );
    }
    let expected_ui = UiConfig {
        language: Language::En,
        ..UiConfig::default()
    };
    assert_eq!(
        parse_ui_language_table(Some("en")).expect("partial table"),
        expected_ui
    );
    assert_eq!(
        parse_ui_language_table(None).expect("empty"),
        UiConfig::default()
    );
    for bad in ["Ja", "EN", "jp", ""] {
        assert_eq!(parse_language_wire(bad), None, "unexpected token {bad:?}");
    }
}

#[test]
fn settings_language_segment_toggles_language_both_directions() {
    let before = AppConfig::default();
    let mut cfg = before;
    assert_eq!(cfg.ui.language, Language::Ja);
    let flags = apply_setting_segment(SettingId::UiLanguage, 1, &mut cfg);
    assert!(flags.changed && flags.language);
    assert_eq!(cfg.ui.language, Language::En);
    assert_ne!(cfg, before);
    assert_eq!(cfg.validate(), Ok(()));
    let flags = apply_setting_segment(SettingId::UiLanguage, 0, &mut cfg);
    assert!(flags.changed && flags.language);
    assert_eq!(cfg.ui.language, Language::Ja);
    assert_eq!(cfg, before);
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn settings_language_segment_tap_saves_redraws_bars_and_is_idempotent_after_release() {
    let cfg = wrist_cfg_zero_offset();
    let (mut state, mut cmds) = two_visible_windows(cfg);
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible && state.is_desktop_visible());
    let mut t = 100_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    let uv = find_settings_hit(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        |hit| hit == SettingsHitTarget::Segment(SettingId::UiLanguage, 1),
    )
    .expect("language segment");
    let mut recorded = tap_settings(&mut state, &cfg, left, &mut t, &mut cmds, uv);
    t += 11;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    recorded.extend_from_slice(&cmds);
    assert_eq!(state.config.ui.language, Language::En);
    assert_eq!(state.settings.active_category, SettingsCategory::Ui);
    assert_eq!(save_count(&recorded), 1);
    assert!(recorded.contains(&AppCommand::RedrawSettings));
    assert!(recorded.contains(&AppCommand::RedrawDesktopBar(0)));
    assert!(recorded.contains(&AppCommand::RedrawDesktopBar(1)));

    t += 11;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    assert_eq!(state.config.ui.language, Language::En);
    assert_eq!(save_count(&cmds), 0);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::RedrawDesktopBar(_)))
    );
}

#[test]
fn external_config_language_change_redraws_wrist_and_visible_bars() {
    let mut cfg = wrist_cfg_zero_offset();
    let (mut state, mut cmds) = two_visible_windows(cfg);
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible && state.is_desktop_visible());
    state.tick(&wrist_frame(120, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    cfg.ui.language = Language::En;
    state.tick(&wrist_frame(140, left, ray_missing_all()), &cfg, &mut cmds);
    assert_eq!(state.config.ui.language, Language::En);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    assert!(cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    assert!(cmds.contains(&AppCommand::RedrawDesktopBar(1)));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    state.tick(&wrist_frame(160, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    assert!(!cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    assert!(!cmds.contains(&AppCommand::RedrawDesktopBar(1)));
}
