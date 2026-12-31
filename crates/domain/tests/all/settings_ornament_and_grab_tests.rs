use crate::common::settings_support::{
    aim_at_settings, close_button_uv, grab_bar_uv, open_settings_rig, settings_tick, tabs_uv_px,
    tap_settings,
};
use crate::common::{ray_missing_all, wrist_frame};
use domain::settings::{
    SETTINGS_MAX_WIDTH_METERS, SETTINGS_MIN_WIDTH_METERS, SettingsHitTarget, hit_test_settings,
    is_settings_opaque_uv,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, InteractionMode, OverlayId,
};
use glam::{Affine3A, Vec3};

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
fn ornament_gap_is_transparent_and_close_button_closes_panel() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    for py in [661.0_f32, 670.0, 679.0] {
        let uv = tabs_uv_px(512.0, py);
        assert!(!is_settings_opaque_uv(uv), "py={py}");
        assert_eq!(
            hit_test_settings(uv, &state.settings, 1, &cfg),
            None,
            "py={py}"
        );
    }
    assert!(is_settings_opaque_uv(tabs_uv_px(512.0, 600.0)));
    let close_uv = close_button_uv();
    assert!(is_settings_opaque_uv(close_uv));
    assert_eq!(
        hit_test_settings(close_uv, &state.settings, 1, &cfg),
        Some(SettingsHitTarget::CloseButton)
    );
    assert_eq!(
        hit_test_settings(grab_bar_uv(), &state.settings, 1, &cfg),
        Some(SettingsHitTarget::GrabBar)
    );
    let mut recorded = tap_settings(&mut state, &cfg, left, &mut t, &mut cmds, close_uv);
    extra_tick(&mut state, &cfg, &mut cmds, left, &mut t);
    recorded.extend_from_slice(&cmds);
    assert!(!state.settings.visible && !state.is_settings_panel_visible());
    assert!(recorded.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
}

#[test]
fn grab_bar_initiates_settings_grab_and_moves_pose() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    let before_pose = state.settings.pose;
    let mut right = aim_at_settings(&state, grab_bar_uv());
    right.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(
        matches!(
            state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Settings,
                ..
            }
        ),
        "mode={:?}",
        state.mode
    );
    right.pose = Affine3A::from_translation(Vec3::new(0.15, 0.05, 0.02)) * right.pose;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(
        (Vec3::from(state.settings.pose.translation) - Vec3::from(before_pose.translation))
            .length()
            > 1e-4
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Settings,
            ..
        }
    )));
    right.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
}

#[test]
fn settings_grab_scale_clamps_between_min_and_max_width() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    let mut right = aim_at_settings(&state, tabs_uv_px(700.0, 300.0));
    right.grab_pressed = true;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(
        matches!(
            state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Settings,
                scale: None,
                ..
            }
        ),
        "mode={:?}",
        state.mode
    );
    right.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Settings,
            scale: Some(_),
            ..
        }
    ));

    let start_pos = Vec3::from(right.pose.translation);
    let axis = (Vec3::from(state.settings.pose.translation) - start_pos).normalize();
    right.pose.translation = (start_pos + axis * 2.0).into();
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(
        (state.settings.width_meters - SETTINGS_MAX_WIDTH_METERS).abs() < 1e-4,
        "width={}",
        state.settings.width_meters
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Settings,
            width_meters,
        } if (*width_meters - SETTINGS_MAX_WIDTH_METERS).abs() < 1e-4
    )));

    right.pose.translation = (start_pos - axis * 2.0).into();
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(
        (state.settings.width_meters - SETTINGS_MIN_WIDTH_METERS).abs() < 1e-4,
        "width={}",
        state.settings.width_meters
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Settings,
            width_meters,
        } if (*width_meters - SETTINGS_MIN_WIDTH_METERS).abs() < 1e-4
    )));

    right.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    right.grab_pressed = false;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    assert!(!matches!(state.mode, InteractionMode::Grabbing { .. }));
}
