use crate::common;

use common::{
    aim_at_wrist_uv, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::{is_wrist_opaque_uv, wrist_world_transform};
use domain::{
    AppCommand, AppState, DOCK_BUTTONS, HOME_BUTTONS, InteractionMode, OverlayId,
    QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT,
    QUICK_SETTINGS_ROW_STRIDE, QUICK_SETTINGS_ROW_Y_START, WRIST_ASPECT_RATIO,
    WRIST_HOME_BATTERY_HIT_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristButtonAction, WristView,
    button_px_rect, hit_test_wrist, new_command_buffer, wrist_buttons_for_view,
};
use glam::Vec2;

fn uv_at_y(y: f32) -> Vec2 {
    Vec2::new(0.5, y / WRIST_TEX_HEIGHT as f32)
}

#[test]
fn wrist_geometry_dock_buttons_battery_hit_and_seven_quick_rows() {
    assert_eq!((WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT), (512, 544));
    assert_eq!(WRIST_ASPECT_RATIO, 512.0 / 544.0);
    assert_eq!(DOCK_BUTTONS.len(), 6);
    let dock_actions = [
        WristButtonAction::AddWindow,
        WristButtonAction::ToggleDesktop,
        WristButtonAction::ToggleKeyboard,
        WristButtonAction::ResetPose,
        WristButtonAction::ToggleMediaPlayer,
        WristButtonAction::ToggleQuickSettings,
    ];
    let dock_x = [15_u32, 97, 179, 261, 343, 425];
    for (i, (action, x)) in dock_actions.into_iter().zip(dock_x).enumerate() {
        let def = &DOCK_BUTTONS[i];
        assert_eq!(def.action, action);
        assert_eq!((def.x, def.y, def.width, def.height), (x, 332, 72, 80));
    }

    assert_eq!(HOME_BUTTONS.len(), 7);
    for d in DOCK_BUTTONS {
        assert!(HOME_BUTTONS.iter().any(|h| h.action == d.action));
    }
    let battery = HOME_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleBatteryDetail)
        .expect("battery button");
    assert_eq!(button_px_rect(battery), WRIST_HOME_BATTERY_HIT_RECT);
    assert_eq!(
        (battery.x, battery.y, battery.width, battery.height),
        (408, 228, 88, 60)
    );

    assert_eq!(QUICK_SETTINGS_ROW_Y_START, 78);
    assert_eq!(QUICK_SETTINGS_ROW_COUNT, 7);
    for i in 0..QUICK_SETTINGS_ROW_COUNT {
        let y = QUICK_SETTINGS_ROW_Y_START + i as u32 * QUICK_SETTINGS_ROW_STRIDE;
        assert!(
            QUICK_SETTINGS_BUTTONS.iter().any(|d| d.y == y),
            "missing quick settings row y={y}"
        );
    }
    let block = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleBlockVrInput)
        .expect("toggle block vr input row");
    assert_eq!(block.height, QUICK_SETTINGS_ROW_HEIGHT);
    assert_eq!(
        block.y,
        QUICK_SETTINGS_ROW_Y_START
            + (QUICK_SETTINGS_ROW_COUNT as u32 - 2) * QUICK_SETTINGS_ROW_STRIDE
    );
    let language = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleLanguage)
        .expect("toggle language row");
    assert_eq!(language.height, QUICK_SETTINGS_ROW_HEIGHT);
    assert_eq!(
        language.y,
        QUICK_SETTINGS_ROW_Y_START
            + (QUICK_SETTINGS_ROW_COUNT as u32 - 1) * QUICK_SETTINGS_ROW_STRIDE
    );
    for (view, count) in [
        (WristView::Home, HOME_BUTTONS.len()),
        (WristView::QuickSettings, QUICK_SETTINGS_BUTTONS.len()),
    ] {
        let defs = wrist_buttons_for_view(view);
        assert_eq!(defs.len(), count);
        for (i, a) in defs.iter().enumerate() {
            let (x, y, w, h) = button_px_rect(a);
            assert!(x + w <= WRIST_TEX_WIDTH && y + h <= WRIST_TEX_HEIGHT);
            assert!((a.u_min - x as f32 / WRIST_TEX_WIDTH as f32).abs() < 1e-6);
            assert!((a.v_min - y as f32 / WRIST_TEX_HEIGHT as f32).abs() < 1e-6);
            assert!((a.u_max - (x + w) as f32 / WRIST_TEX_WIDTH as f32).abs() < 1e-6);
            assert!((a.v_max - (y + h) as f32 / WRIST_TEX_HEIGHT as f32).abs() < 1e-6);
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
fn transparent_gap_and_bottom_margin_are_non_interactive() {
    for y in [310.0_f32, 430.0, 480.0, 540.0] {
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
    let gap_ray = aim_at_wrist_uv(wrist_world, &cfg, uv_at_y(310.0));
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
