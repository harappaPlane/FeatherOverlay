use crate::common;

use common::bar_sim::{bar_button_uv_for, click_bar, fps_chip_uv, monitor_switch_button_uv};
use common::{
    dual_monitors, frame, ray_missing_all, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, ControllerSample, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH,
    DESKTOP_FPS_PRESETS, DesktopBarAction, InteractionMode, MAX_OPACITY_PERCENT,
    MIN_OPACITY_PERCENT, OverlayId, WindowId, WristButtonAction, desktop_bar_relative_pose,
    hit_test_desktop_bar, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

fn aim_win(state: &AppState, wid: WindowId, uv: Vec2) -> ControllerSample {
    let win = state.window(wid).expect("window");
    let local = Vec3::new((uv.x - 0.5) * win.size.0, (0.5 - uv.y) * win.size.1, 1.0);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(win.pose.transform_point3(local)),
        ..Default::default()
    }
}

#[test]
fn bar_hit_test_respects_640x480_transparent_lower_passthrough_and_locked_rules() {
    assert_eq!((DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT), (640, 480));
    assert_eq!(DESKTOP_FPS_PRESETS, [30, 60, 90]);
    assert_eq!((MIN_OPACITY_PERCENT, MAX_OPACITY_PERCENT), (10, 100));
    let lock = bar_button_uv_for(DesktopBarAction::ToggleLock, 2);
    let mon = monitor_switch_button_uv();
    let settings = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    let del = bar_button_uv_for(DesktopBarAction::DeleteWindow, 2);
    let fps60 = fps_chip_uv(1);

    assert_eq!(
        hit_test_desktop_bar(lock, false, false, 2),
        Some(DesktopBarAction::ToggleLock)
    );
    assert_eq!(
        hit_test_desktop_bar(mon, false, false, 2),
        Some(DesktopBarAction::MonitorSwitch)
    );
    assert_eq!(
        hit_test_desktop_bar(settings, false, false, 2),
        Some(DesktopBarAction::ToggleSettings)
    );
    assert_eq!(
        hit_test_desktop_bar(del, false, false, 2),
        Some(DesktopBarAction::DeleteWindow)
    );
    assert_eq!(hit_test_desktop_bar(fps60, false, false, 2), None);
    assert_eq!(
        hit_test_desktop_bar(fps60, false, true, 2),
        Some(DesktopBarAction::SetFps(60))
    );
    assert_eq!(
        hit_test_desktop_bar(lock, true, true, 2),
        Some(DesktopBarAction::ToggleLock)
    );
    assert_eq!(
        hit_test_desktop_bar(del, true, true, 2),
        Some(DesktopBarAction::DeleteWindow)
    );
    assert_eq!(hit_test_desktop_bar(settings, true, true, 2), None);
    assert_eq!(hit_test_desktop_bar(mon, true, true, 2), None);
}

#[test]
fn per_window_lock_blocks_only_locked_body_while_other_window_and_bar_unlock_delete_work() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    for _ in 0..2 {
        tap_wrist_button(
            &mut state,
            &cfg,
            left,
            WristButtonAction::AddWindow,
            &mut t,
            &mut cmds,
        );
    }
    for (wid, x) in [(0_u8, -1.2_f32), (1_u8, 1.2_f32)] {
        let win = state.window_mut(wid).unwrap();
        win.pose = Affine3A::from_translation(Vec3::new(x, 0.0, -1.5));
        win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
    }

    let lock_uv = bar_button_uv_for(DesktopBarAction::ToggleLock, 2);
    let del_uv = bar_button_uv_for(DesktopBarAction::DeleteWindow, 2);
    click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    assert!(state.is_window_locked(0) && !state.is_window_locked(1));

    let mut on_w0 = aim_win(&state, 0, Vec2::new(0.5, 0.5));
    on_w0.trigger_value = 0.9;
    on_w0.grab_pressed = true;
    t += 11;
    state.tick(&frame(t, on_w0), &cfg, &mut cmds);
    assert_eq!(state.mode, InteractionMode::Idle);
    assert_eq!(state.high_priority_hand(), None);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MouseButton { .. }))
    );

    t += 11;
    state.tick(
        &frame(t, aim_win(&state, 1, Vec2::new(0.5, 0.5))),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::Hovering {
            target: OverlayId::Desktop(1),
            ..
        }
    ));

    click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    assert!(!state.is_window_locked(0));
    click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    assert!(state.is_window_locked(0));
    let del_cmds = click_bar(&mut state, &cfg, 0, del_uv, &mut t, &mut cmds);
    assert!(del_cmds.contains(&AppCommand::DetachWindow { window_id: 0 }));
    assert!(state.window(0).is_none() && state.window_count() == 1);
}
