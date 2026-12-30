use crate::common;
use crate::common::settings_support::{
    aim_at_settings, category_center_uv, find_settings_hit, find_slider_uvs, open_settings_rig,
    settings_tick, tap_settings,
};

use common::{ensure_window_zero, ray_missing_all};
use domain::settings::{SettingId, SettingsCategory, SettingsHitTarget};
use domain::{AppCommand, AppState, InteractionMode, OverlayId};
use glam::Vec2;

fn assert_display_opacity_tracks(state: &AppState, cmds: &[AppCommand]) {
    let opacity = state.config.display.opacity;
    let win = state.window(0).expect("window 0 must exist");
    assert!((win.opacity - opacity).abs() < 1e-6);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop(0),
            alpha,
        } if (*alpha - opacity).abs() < 1e-5
    )));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
}

#[test]
fn display_opacity_slider_updates_open_windows_live_and_saves_on_release() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    assert_eq!(ensure_window_zero(&mut state, &mut cmds), 0);
    assert!(state.is_desktop_visible());
    tap_settings(
        &mut state,
        &cfg,
        left,
        &mut t,
        &mut cmds,
        category_center_uv(SettingsCategory::Display),
    );
    assert_eq!(state.settings.active_category, SettingsCategory::Display);

    let (left_uv, right_uv) = find_slider_uvs(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        SettingId::DisplayOpacity,
    );

    let mut press = aim_at_settings(&state, left_uv);
    press.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, press, &mut t);
    assert_eq!(
        state.settings.active_slider,
        Some(SettingId::DisplayOpacity)
    );
    assert!(matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(SettingId::DisplayOpacity),
            ..
        }
    ));
    assert_display_opacity_tracks(&state, &cmds);
    let after_press = state.config.display.opacity;
    assert!(
        after_press < 0.5,
        "press did not lower opacity: {after_press}"
    );

    let mid_uv = Vec2::new((left_uv.x + right_uv.x) * 0.5, left_uv.y);
    let mut drag = aim_at_settings(&state, mid_uv);
    drag.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, drag, &mut t);
    assert_display_opacity_tracks(&state, &cmds);
    assert!((state.config.display.opacity - after_press).abs() > 1e-3);

    let mut release = aim_at_settings(&state, mid_uv);
    release.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, release, &mut t);
    let saves = cmds
        .iter()
        .filter(|c| **c == AppCommand::SaveConfigAsync)
        .count();
    assert_eq!(saves, 1);
    assert_eq!(state.settings.active_slider, None);
    assert!(!matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(_),
            ..
        }
    ));
}

#[test]
fn mid_drag_disable_cancels_settings_slider_without_mutating_value() {
    let (mut cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    assert!(!cfg.ui.reduce_transparency);
    let (left_uv, right_uv) = find_slider_uvs(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        SettingId::UiPanelOpacity,
    );

    let mut press = aim_at_settings(&state, left_uv);
    press.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, press, &mut t);
    assert_eq!(
        state.settings.active_slider,
        Some(SettingId::UiPanelOpacity)
    );
    assert!(matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(SettingId::UiPanelOpacity),
            ..
        }
    ));
    let dragged = state.config.ui.panel_opacity;
    assert!((dragged - 0.3).abs() < 0.05, "dragged={dragged}");

    cfg.ui.reduce_transparency = true;
    cfg.ui.panel_opacity = 0.55;
    let reloaded_opacity = cfg.ui.panel_opacity;
    let mut moved = aim_at_settings(&state, right_uv);
    moved.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, moved, &mut t);
    assert_eq!(state.settings.active_slider, None);
    assert!(!matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(_),
            ..
        }
    ));
    assert!((state.config.ui.panel_opacity - reloaded_opacity).abs() < 1e-6);

    settings_tick(&mut state, &cfg, &mut cmds, left, moved, &mut t);
    assert_eq!(state.settings.active_slider, None);
    assert!(!matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(_),
            ..
        }
    ));
    assert!((state.config.ui.panel_opacity - reloaded_opacity).abs() < 1e-6);
}

#[test]
fn reset_category_on_defaults_does_not_emit_spurious_save() {
    let (mut cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    let cat = SettingsCategory::Performance;
    tap_settings(
        &mut state,
        &cfg,
        left,
        &mut t,
        &mut cmds,
        category_center_uv(cat),
    );
    assert_eq!(state.settings.active_category, cat);

    let reset_uv = find_settings_hit(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        |hit| hit == SettingsHitTarget::ResetCategory(cat),
    )
    .expect("reset category button must exist");
    let recorded = tap_settings(&mut state, &cfg, left, &mut t, &mut cmds, reset_uv);
    assert!(!recorded.contains(&AppCommand::SaveConfigAsync));
    assert_eq!(state.config.performance.input_fps, 90);

    cfg.performance.input_fps = 120;
    settings_tick(&mut state, &cfg, &mut cmds, left, ray_missing_all(), &mut t);
    assert_eq!(state.config.performance.input_fps, 120);

    let recorded = tap_settings(&mut state, &cfg, left, &mut t, &mut cmds, reset_uv);
    assert_eq!(state.config.performance.input_fps, 90);
    assert!(recorded.contains(&AppCommand::SaveConfigAsync));
}
