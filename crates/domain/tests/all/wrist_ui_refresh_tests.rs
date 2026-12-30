use crate::common;

use common::{
    aim_at_wrist_uv, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::{is_wrist_opaque_uv, wrist_world_transform};
use domain::{
    AppCommand, AppState, DOCK_BUTTONS, HOME_BUTTONS, InteractionMode, OverlayId,
    WRIST_ASPECT_RATIO, WRIST_HOME_BATTERY_HIT_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH,
    WristButtonAction, button_px_rect, hit_test_wrist, new_command_buffer,
};
use glam::Vec2;

fn uv_at_y(y: f32) -> Vec2 {
    Vec2::new(0.5, y / WRIST_TEX_HEIGHT as f32)
}

#[test]
fn wrist_geometry_dock_buttons_battery_hit_and_compact_layout() {
    assert_eq!((WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT), (512, 424));
    assert!((WRIST_ASPECT_RATIO - 512.0 / 424.0).abs() < 1e-6);
    assert_eq!(DOCK_BUTTONS.len(), 6);
    let dock_actions = [
        WristButtonAction::AddWindow,
        WristButtonAction::ToggleDesktop,
        WristButtonAction::ToggleKeyboard,
        WristButtonAction::ResetPose,
        WristButtonAction::ToggleMediaPlayer,
        WristButtonAction::ToggleSettings,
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
        (392, 232, 104, 56)
    );

    for (i, a) in HOME_BUTTONS.iter().enumerate() {
        let (x, y, w, h) = button_px_rect(a);
        assert!(x + w <= WRIST_TEX_WIDTH && y + h <= WRIST_TEX_HEIGHT);
        assert!((a.u_min - x as f32 / WRIST_TEX_WIDTH as f32).abs() < 1e-6);
        assert!((a.v_min - y as f32 / WRIST_TEX_HEIGHT as f32).abs() < 1e-6);
        assert!((a.u_max - (x + w) as f32 / WRIST_TEX_WIDTH as f32).abs() < 1e-6);
        assert!((a.v_max - (y + h) as f32 / WRIST_TEX_HEIGHT as f32).abs() < 1e-6);
        let center = Vec2::new((a.u_min + a.u_max) * 0.5, (a.v_min + a.v_max) * 0.5);
        assert_eq!(hit_test_wrist(center), Some(a.action));
        for b in HOME_BUTTONS.iter().skip(i + 1) {
            let overlap = x < b.x + b.width && x + w > b.x && y < b.y + b.height && y + h > b.y;
            assert!(!overlap, "buttons {} and {} overlap", a.label, b.label);
        }
    }
}

#[test]
fn transparent_gap_and_out_of_range_uv_are_non_interactive() {
    for y in [300.5_f32, 310.0, 319.5] {
        let uv = uv_at_y(y);
        assert!(!is_wrist_opaque_uv(uv), "y={y}");
        assert_eq!(hit_test_wrist(uv), None, "y={y}");
    }
    for y in [200.0_f32, 330.0, 420.0] {
        assert!(is_wrist_opaque_uv(uv_at_y(y)), "y={y}");
    }
    for bad in [
        Vec2::NAN,
        Vec2::INFINITY,
        Vec2::NEG_INFINITY,
        Vec2::new(-0.01, 0.5),
        Vec2::new(1.01, 0.5),
        Vec2::new(0.5, 1.01),
        Vec2::new(0.5, 310.0 / 424.0),
    ] {
        assert!(!is_wrist_opaque_uv(bad), "uv={bad:?}");
        assert_eq!(hit_test_wrist(bad), None, "uv={bad:?}");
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
