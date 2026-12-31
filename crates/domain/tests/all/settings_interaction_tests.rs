use crate::common;
use crate::common::settings_support::{
    aim_at_settings, category_center_uv, find_slider_uvs, open_settings_rig, settings_tick,
    tap_settings,
};

use common::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::settings::{
    ALL_SETTINGS_CATEGORIES, SETTINGS_DEFAULT_WIDTH_METERS, SETTINGS_SPAWN_DISTANCE_METERS,
    SettingId, SettingsCategory,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, FrameInput, InteractionMode,
    OverlayId, WristButtonAction, new_command_buffer,
};
use glam::Vec3;

fn extra_tick(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    left: ControllerSample,
    t: &mut u64,
) {
    *t += 11;
    state.tick(&wrist_frame(*t, left, ray_missing_all()), cfg, cmds);
}

#[test]
fn wrist_gear_opens_and_closes_settings_at_front_spawn_even_when_desktop_hidden() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!state.is_desktop_visible() && state.wrist.visible);

    let mut recorded = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    extra_tick(&mut state, &cfg, &mut cmds, left, &mut t);
    recorded.extend_from_slice(&cmds);
    assert!(state.settings.visible && state.is_settings_panel_visible());
    assert!(!state.is_desktop_visible());
    let hmd = FrameInput::default().hmd_pose;
    let expected = domain::math::hmd_front_pose(hmd, SETTINGS_SPAWN_DISTANCE_METERS);
    assert!(
        (Vec3::from(state.settings.pose.translation) - Vec3::from(expected.translation)).length()
            < 1e-4
    );
    assert!(
        state
            .settings
            .pose
            .to_cols_array()
            .iter()
            .zip(expected.to_cols_array().iter())
            .all(|(a, b)| (a - b).abs() < 1e-4)
    );
    assert!((state.settings.width_meters - SETTINGS_DEFAULT_WIDTH_METERS).abs() < 1e-6);
    assert!(recorded.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Settings,
            ..
        }
    )));
    assert!(recorded.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Settings,
            width_meters,
        } if (*width_meters - SETTINGS_DEFAULT_WIDTH_METERS).abs() < 1e-6
    )));
    assert!(recorded.contains(&AppCommand::RedrawSettings));
    assert!(recorded.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: true,
    }));

    let mut closed = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    extra_tick(&mut state, &cfg, &mut cmds, left, &mut t);
    closed.extend_from_slice(&cmds);
    assert!(!state.settings.visible && !state.is_settings_panel_visible());
    assert!(closed.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
}

#[test]
fn all_sidebar_categories_switch_reset_scroll_and_redraw() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    assert_eq!(ALL_SETTINGS_CATEGORIES.len(), 7);
    for cat in ALL_SETTINGS_CATEGORIES {
        if state.settings.active_category == cat {
            state.settings.active_category = if cat == SettingsCategory::Ui {
                SettingsCategory::Display
            } else {
                SettingsCategory::Ui
            };
        }
        state.settings.scroll_offset = 9.5;
        let recorded = tap_settings(
            &mut state,
            &cfg,
            left,
            &mut t,
            &mut cmds,
            category_center_uv(cat),
        );
        assert_eq!(state.settings.active_category, cat, "category {cat:?}");
        assert_eq!(state.settings.scroll_offset, 0.0, "category {cat:?}");
        assert!(
            recorded.contains(&AppCommand::RedrawSettings),
            "category {cat:?} must redraw"
        );
    }
}

#[test]
fn slider_drag_live_previews_without_save_and_saves_once_on_release() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    let (left_uv, right_uv) = find_slider_uvs(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        SettingId::UiBorderStrength,
    );
    let mut right = aim_at_settings(&state, right_uv);
    right.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert_eq!(
        state.settings.active_slider,
        Some(SettingId::UiBorderStrength)
    );
    assert!(matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(SettingId::UiBorderStrength),
            ..
        }
    ));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    let after_press = state.config.ui.border_strength;

    let mut drag = aim_at_settings(&state, left_uv);
    drag.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, drag, &mut t);
    assert!((state.config.ui.border_strength - after_press).abs() > 1e-4);
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    settings_tick(&mut state, &cfg, &mut cmds, left, drag, &mut t);
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));

    drag.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, drag, &mut t);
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
    settings_tick(&mut state, &cfg, &mut cmds, left, drag, &mut t);
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
}
