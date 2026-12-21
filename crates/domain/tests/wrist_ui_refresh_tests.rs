mod common;

use common::{
    aim_at_wrist_uv, ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::{is_wrist_opaque_uv, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, BATTERY_DETAIL_BUTTONS, DOCK_BUTTONS, HOME_BUTTONS,
    InteractionMode, OverlayId, QUICK_SETTINGS_BUTTONS, WRIST_ASPECT_RATIO,
    WRIST_HOME_BATTERY_HIT_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristButtonAction, WristView,
    button_px_rect, hit_test_wrist, new_command_buffer, wrist_buttons_for_view,
};
use glam::Vec2;

fn setup() -> (
    AppConfig,
    AppState,
    domain::CommandBuffer,
    domain::ControllerSample,
) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    (cfg, state, cmds, left)
}

fn uv_at_y(y: f32) -> Vec2 {
    Vec2::new(0.5, y / WRIST_TEX_HEIGHT as f32)
}

#[test]
fn wrist_geometry_dock_buttons_battery_hit_and_five_quick_rows() {
    assert_eq!((WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT), (512, 620));
    assert_eq!(WRIST_ASPECT_RATIO, 512.0 / 620.0);
    assert_eq!(DOCK_BUTTONS.len(), 5);
    for def in DOCK_BUTTONS {
        assert_eq!((def.width, def.height), (80, 80), "{}", def.label);
    }
    for action in [
        WristButtonAction::AddWindow,
        WristButtonAction::ToggleDesktop,
        WristButtonAction::ToggleKeyboard,
        WristButtonAction::ResetPose,
        WristButtonAction::ToggleQuickSettings,
    ] {
        assert!(DOCK_BUTTONS.iter().any(|d| d.action == action));
    }
    let battery = HOME_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleBatteryDetail)
        .expect("battery button");
    assert_eq!(button_px_rect(battery), WRIST_HOME_BATTERY_HIT_RECT);
    assert_eq!((battery.width, battery.height), (88, 60));
    assert_eq!(HOME_BUTTONS.len(), 6);

    let row_ys = [166_u32, 250, 334, 418, 502];
    for y in row_ys {
        assert!(
            QUICK_SETTINGS_BUTTONS.iter().any(|d| d.y == y),
            "missing quick settings row y={y}"
        );
    }
    for (view, count) in [
        (WristView::Home, HOME_BUTTONS.len()),
        (WristView::BatteryDetail, BATTERY_DETAIL_BUTTONS.len()),
        (WristView::QuickSettings, QUICK_SETTINGS_BUTTONS.len()),
    ] {
        let defs = wrist_buttons_for_view(view);
        assert_eq!(defs.len(), count);
        for (i, a) in defs.iter().enumerate() {
            let (x, y, w, h) = button_px_rect(a);
            assert!(x + w <= WRIST_TEX_WIDTH && y + h <= WRIST_TEX_HEIGHT);
            assert!((a.u_min - x as f32 / 512.0).abs() < 1e-6);
            assert!((a.v_max - (y + h) as f32 / 620.0).abs() < 1e-6);
            let center = Vec2::new((a.u_min + a.u_max) * 0.5, (a.v_min + a.v_max) * 0.5);
            assert_eq!(hit_test_wrist(center, view), Some(a.action));
            for b in defs.iter().skip(i + 1) {
                let overlap = x < b.x + b.width && x + w > b.x && y < b.y + b.height && y + h > b.y;
                assert!(!overlap, "buttons {} and {} overlap", a.label, b.label);
            }
        }
    }
}

#[test]
fn transparent_gap_top_toast_band_and_bottom_margin_are_non_interactive() {
    for y in [32.0_f32, 386.0, 560.0] {
        let uv = uv_at_y(y);
        assert!(!is_wrist_opaque_uv(uv, WristView::Home), "y={y}");
        assert_eq!(hit_test_wrist(uv, WristView::Home), None, "y={y}");
    }
    assert!(is_wrist_opaque_uv(uv_at_y(200.0), WristView::Home));
    for bad in [Vec2::NAN, Vec2::INFINITY, Vec2::new(-0.01, 0.5)] {
        assert!(!is_wrist_opaque_uv(bad, WristView::Home));
        assert_eq!(hit_test_wrist(bad, WristView::Home), None);
    }
}

#[test]
fn ray_through_transparent_gap_passes_through_to_desktop_behind() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let gap_ray = aim_at_wrist_uv(wrist_world, &cfg, uv_at_y(386.0));
    state.tick(&wrist_frame(100, left, gap_ray), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert!(matches!(
        state.mode,
        InteractionMode::Hovering {
            target: OverlayId::Desktop(0),
            ..
        }
    ));
    assert!(
        cmds.iter()
            .any(|c| matches!(c, AppCommand::MoveMouseAbs { .. }))
    );

    let opaque_ray = aim_at_wrist_uv(wrist_world, &cfg, uv_at_y(200.0));
    state.tick(&wrist_frame(120, left, opaque_ray), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::WristInteracting { .. }
    ));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MoveMouseAbs { .. }))
    );
}

#[test]
fn quick_settings_actions_emit_commands_and_update_config_with_save() {
    let (cfg, mut state, mut cmds, left) = setup();
    let mut t = 100_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::QuickSettings);

    let theme_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::CycleTheme,
        &mut t,
        &mut cmds,
    );
    assert!(theme_cmds.contains(&AppCommand::CycleTheme));

    assert!(!state.effective_config().ui.reduce_transparency);
    let reduce_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleReduceTransparency,
        &mut t,
        &mut cmds,
    );
    assert!(state.effective_config().ui.reduce_transparency);
    assert!(reduce_cmds.contains(&AppCommand::SaveConfigAsync));

    let before_size = state.effective_config().keyboard.size;
    let size_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::CycleKeyboardSize,
        &mut t,
        &mut cmds,
    );
    assert_ne!(state.effective_config().keyboard.size, before_size);
    assert!(size_cmds.contains(&AppCommand::SaveConfigAsync));
    assert!(size_cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetKeyboardLayout { size, .. } if *size == state.effective_config().keyboard.size
    )));

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::Home);
}
