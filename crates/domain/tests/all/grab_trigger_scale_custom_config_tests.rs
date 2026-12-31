use crate::common::settings_support::{
    aim_at_settings, category_center_uv, find_slider_uvs, settings_tick, tap_settings,
};
use crate::common::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_frame, wrist_left_facing_hmd,
};
use crate::grab_scale_custom_support::custom_and_default_windows;
use crate::grab_scale_test_support::{
    affine_close, approx, base_cfg, has_width_tol, save_count, tick_right, wrist_scale_cfg,
};
use domain::settings::{SettingId, SettingsCategory};
use domain::{AppCommand, ControllerSample, OverlayId, WristButtonAction, math};

#[test]
fn settings_diagonal_slider_updates_only_default_windows() {
    let cfg = wrist_scale_cfg();
    let (cfg, mut state, mut cmds, mut t, custom) =
        custom_and_default_windows(cfg, single_monitor());
    let w0_before = *state.window(0).unwrap();
    let left = wrist_left_facing_hmd();
    t += 11;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    assert!(state.settings.visible);
    tap_settings(
        &mut state,
        &cfg,
        left,
        &mut t,
        &mut cmds,
        category_center_uv(SettingsCategory::Display),
    );
    assert_eq!(state.settings.active_category, SettingsCategory::Display);
    let (_, right_uv) = find_slider_uvs(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        SettingId::DisplayDiagonalMeters,
    );
    let mut right = aim_at_settings(&state, right_uv);
    let mut recorded = Vec::new();
    right.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    recorded.extend_from_slice(&cmds);
    right.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    recorded.extend_from_slice(&cmds);
    let new_diag = state.config.display.diagonal_meters;
    assert!(!approx(new_diag, cfg.display.diagonal_meters, 1e-6));
    assert!(approx(state.config.display.diagonal_meters, new_diag, 1e-4));
    assert!(save_count(&recorded) >= 1);

    let w0 = *state.window(0).unwrap();
    let w1 = *state.window(1).unwrap();
    assert!(approx(w0.custom_diagonal_meters.unwrap(), custom, 1e-6));
    assert_eq!(w0.size.0, w0_before.size.0);
    assert_eq!(w0.size.1, w0_before.size.1);
    assert_eq!(w0.bar_pose, w0_before.bar_pose);
    assert!(w1.custom_diagonal_meters.is_none());
    let expected_w1 = math::size_from_diagonal(new_diag, 1920, 1080).unwrap();
    assert!(approx(w1.size.0, expected_w1.0, 1e-4));
    assert!(approx(w1.size.1, expected_w1.1, 1e-4));
    assert!(has_width_tol(
        &recorded,
        OverlayId::Desktop(1),
        expected_w1.0,
        1e-4
    ));
    assert!(recorded.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(1),
            transform,
        } if affine_close(*transform, w1.bar_pose, 1e-4)
    )));
    assert!(!recorded.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(0),
            ..
        }
    )));
    assert!(!recorded.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(0),
            ..
        }
    )));
}

#[test]
fn external_diagonal_config_updates_only_default_windows() {
    let cfg = base_cfg();
    let (cfg, mut state, mut cmds, mut t, custom) =
        custom_and_default_windows(cfg, single_monitor());
    let w0_before = *state.window(0).unwrap();
    let w1_before = *state.window(1).unwrap();
    let mut next_cfg = cfg;
    next_cfg.display.diagonal_meters = 2.0;
    tick_right(
        &mut state,
        &next_cfg,
        &mut cmds,
        &mut t,
        ControllerSample::default(),
    );
    assert!(approx(state.config.display.diagonal_meters, 2.0, 1e-6));
    let w0 = *state.window(0).unwrap();
    let w1 = *state.window(1).unwrap();
    assert!(approx(w0.custom_diagonal_meters.unwrap(), custom, 1e-6));
    assert_eq!(w0.size.0, w0_before.size.0);
    assert_eq!(w0.size.1, w0_before.size.1);
    assert_eq!(w0.bar_pose, w0_before.bar_pose);
    assert!(w1.custom_diagonal_meters.is_none());
    let expected_w1 = math::size_from_diagonal(2.0, 1920, 1080).unwrap();
    assert!(approx(w1.size.0, expected_w1.0, 1e-4));
    assert!(approx(w1.size.1, expected_w1.1, 1e-4));
    assert_ne!(w1.size.0, w1_before.size.0);
    assert!(has_width_tol(
        &cmds,
        OverlayId::Desktop(1),
        expected_w1.0,
        1e-4
    ));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(1),
            transform,
        } if affine_close(*transform, w1.bar_pose, 1e-4)
    )));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(0),
            ..
        }
    )));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(0),
            ..
        }
    )));
}
