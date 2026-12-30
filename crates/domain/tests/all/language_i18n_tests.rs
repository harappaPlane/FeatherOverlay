use crate::common;

use common::language_wire::{language_wire, parse_language_wire, parse_ui_language_table};
use common::{aim_at_wrist_button, ensure_window_zero, ray_missing_all, single_monitor};
use common::{wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd};
use domain::WristButtonAction::{ToggleLanguage, ToggleQuickSettings};
use domain::wrist::{apply_quick_setting, hit_test_wrist, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, Language, QUICK_SETTINGS_BUTTONS,
    QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT, QUICK_SETTINGS_ROW_STRIDE,
    QUICK_SETTINGS_ROW_Y_START, UiConfig, WRIST_EXPANDED_PLATE_RECT, WristButtonDef, WristView,
    button_px_rect, new_command_buffer,
};
use glam::{Affine3A, Vec2};

fn center_uv(def: &WristButtonDef) -> Vec2 {
    Vec2::new((def.u_min + def.u_max) * 0.5, (def.v_min + def.v_max) * 0.5)
}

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

fn redraws_all(cmds: &CommandBuffer) -> bool {
    cmds.contains(&AppCommand::RedrawWristUi)
        && cmds.contains(&AppCommand::RedrawDesktopBar(0))
        && cmds.contains(&AppCommand::RedrawDesktopBar(1))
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
fn quick_settings_seven_row_layout_hits_language_without_overlap() {
    assert_eq!(QUICK_SETTINGS_ROW_COUNT, 7);
    assert_eq!(QUICK_SETTINGS_ROW_Y_START, 78);
    assert_eq!(QUICK_SETTINGS_ROW_STRIDE, 62);
    assert_eq!(QUICK_SETTINGS_ROW_HEIGHT, 52);
    assert_eq!(QUICK_SETTINGS_BUTTONS.len(), 10);
    assert_eq!(WRIST_EXPANDED_PLATE_RECT, (0, 0, 512, 528));
    let lang = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|d| d.action == ToggleLanguage)
        .expect("ToggleLanguage row");
    assert_eq!(button_px_rect(lang), (340, 450, 152, 52));
    assert_eq!(
        hit_test_wrist(center_uv(lang), WristView::QuickSettings),
        Some(ToggleLanguage)
    );
    let last_y = QUICK_SETTINGS_ROW_Y_START
        + (QUICK_SETTINGS_ROW_COUNT as u32 - 1) * QUICK_SETTINGS_ROW_STRIDE;
    assert_eq!(lang.y, last_y);
    let (rx, ry, rw, rh) = WRIST_EXPANDED_PLATE_RECT;
    for (i, a) in QUICK_SETTINGS_BUTTONS.iter().enumerate() {
        let (x, y, w, h) = button_px_rect(a);
        let inside = x >= rx && y >= ry && x + w <= rx + rw && y + h <= ry + rh;
        assert!(inside, "button {} outside expanded plate", a.label);
        let hit = hit_test_wrist(center_uv(a), WristView::QuickSettings);
        assert_eq!(hit, Some(a.action), "center hit failed for {}", a.label);
        for b in &QUICK_SETTINGS_BUTTONS[i + 1..] {
            let (bx, by, bw, bh) = button_px_rect(b);
            let overlap = x < bx + bw && x + w > bx && y < by + bh && y + h > by;
            assert!(!overlap, "{} overlaps {}", a.label, b.label);
        }
    }
    for bad in [Vec2::NAN, Vec2::INFINITY, Vec2::NEG_INFINITY] {
        assert_eq!(hit_test_wrist(bad, WristView::QuickSettings), None);
    }
}

#[test]
fn apply_quick_setting_toggles_language_both_directions() {
    let before = AppConfig::default();
    let mut cfg = before;
    assert_eq!(cfg.ui.language, Language::Ja);
    assert!(apply_quick_setting(ToggleLanguage, &mut cfg));
    assert_eq!(cfg.ui.language, Language::En);
    assert_ne!(cfg, before);
    assert_eq!(cfg.validate(), Ok(()));
    assert!(apply_quick_setting(ToggleLanguage, &mut cfg));
    assert_eq!(cfg.ui.language, Language::Ja);
    assert_eq!(cfg, before);
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn wrist_language_tap_toggles_saves_and_redraws_with_multitick_edges() {
    let cfg = wrist_cfg_zero_offset();
    let (mut state, mut cmds) = two_visible_windows(cfg);
    let left = wrist_left_facing_hmd();
    let step = |state: &mut AppState, cmds: &mut CommandBuffer, right, t: u64| {
        state.tick(&wrist_frame(t, left, right), &cfg, cmds);
    };
    let mut t = 100_u64;
    step(&mut state, &mut cmds, ray_missing_all(), t);
    assert!(state.wrist.visible && state.is_desktop_visible());
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut right = aim_at_wrist_button(wrist_world, &cfg, ToggleQuickSettings, WristView::Home);
    right.trigger_value = 0.9;
    t += 20;
    step(&mut state, &mut cmds, right, t);
    right.trigger_value = 0.0;
    t += 20;
    step(&mut state, &mut cmds, right, t);
    assert_eq!(state.wrist.view, WristView::QuickSettings);
    right = aim_at_wrist_button(wrist_world, &cfg, ToggleLanguage, WristView::QuickSettings);
    right.trigger_value = 0.9;
    for _ in 0..3 {
        t += 11;
        step(&mut state, &mut cmds, right, t);
        assert_eq!(save_count(&cmds), 0);
        assert_eq!(state.effective_config().ui.language, Language::Ja);
    }
    right.trigger_value = 0.0;
    t += 11;
    step(&mut state, &mut cmds, right, t);
    assert_eq!(state.effective_config().ui.language, Language::En);
    assert_eq!(save_count(&cmds), 1);
    assert!(redraws_all(&cmds));

    t += 11;
    step(&mut state, &mut cmds, right, t);
    assert_eq!(state.effective_config().ui.language, Language::En);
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
    assert!(redraws_all(&cmds));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    state.tick(&wrist_frame(160, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    assert!(!cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    assert!(!cmds.contains(&AppCommand::RedrawDesktopBar(1)));
}
