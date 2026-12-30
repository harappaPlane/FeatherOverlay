use crate::common;

use common::bar_sim::{
    assert_affine_close, bar_button_uv_for, click_bar, desktop_sample, is_bar_interacting,
    is_grabbing_desktop, is_hovering_desktop, lock_button_uv, monitor_switch_button_uv,
    settings_button_uv, setup_no_wrist, step_locked_idle, target_transform,
    toggle_keyboard_missing, track_laser, two_monitor_layout,
};
use common::{aim_at_keyboard_key, frame, ray_missing_all, single_monitor};
use domain::DesktopBarAction::{DeleteWindow, MonitorSwitch, ToggleLock, ToggleSettings};
use domain::{
    AppCommand, DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS, KeyboardLayoutKind, OverlayId,
    bar_button_px_rect, desktop_bar_relative_pose, hit_test_desktop_bar as hit,
};
use glam::Vec2;

#[test]
fn non_hover_grab_is_ignored_p1_15() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(single_monitor());
    let mut away = ray_missing_all();
    away.grab_pressed = true;
    state.tick(&frame(10, away), &cfg, &mut cmds);
    assert!(!is_grabbing_desktop(&state, 0));
    assert!(target_transform(&cmds, OverlayId::Desktop(0)).is_none());
    for now in [21_u64, 32, 43] {
        state.tick(&frame(now, away), &cfg, &mut cmds);
        assert!(!is_grabbing_desktop(&state, 0));
        assert!(target_transform(&cmds, OverlayId::Desktop(0)).is_none());
    }
    let on_desktop = desktop_sample(&state, Vec2::new(0.5, 0.5), 0.0, true);
    state.tick(&frame(54, on_desktop), &cfg, &mut cmds);
    assert!(!is_grabbing_desktop(&state, 0));
    assert!(target_transform(&cmds, OverlayId::Desktop(0)).is_none());
}

#[test]
fn hover_grab_starts_and_syncs_desktop_bar_pose() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(single_monitor());
    let mut c = desktop_sample(&state, Vec2::new(0.5, 0.5), 0.0, true);
    state.tick(&frame(10, c), &cfg, &mut cmds);
    assert!(is_grabbing_desktop(&state, 0));
    let before_bar = state.window(0).unwrap().bar_pose;
    c.pose.translation.x += 0.12;
    c.pose.translation.y += 0.04;
    state.tick(&frame(21, c), &cfg, &mut cmds);
    assert!(is_grabbing_desktop(&state, 0));
    let dt_xf = target_transform(&cmds, OverlayId::Desktop(0)).expect("Desktop(0) transform");
    let bar_xf = target_transform(&cmds, OverlayId::DesktopBar(0)).expect("DesktopBar(0)");
    let win = state.window(0).unwrap();
    let expected = desktop_bar_relative_pose(win.pose, win.size.1);
    assert_affine_close(dt_xf, win.pose, 1e-4);
    assert_affine_close(bar_xf, win.bar_pose, 1e-4);
    assert_affine_close(win.bar_pose, expected, 1e-4);
    assert!((win.bar_pose.translation - before_bar.translation).length() > 1e-3);
    let fallback = desktop_bar_relative_pose(win.pose, 0.7);
    for bad_h in [f32::NAN, 0.0, -0.2] {
        assert_affine_close(desktop_bar_relative_pose(win.pose, bad_h), fallback, 1e-5);
    }
    let taller = desktop_bar_relative_pose(win.pose, win.size.1 + 0.2);
    assert!((taller.translation - expected.translation).length() > 1e-3);
}

#[test]
fn hit_test_desktop_bar_lock_and_passthrough() {
    assert!((DESKTOP_BAR_ASPECT_RATIO - 640.0 / 480.0).abs() < 1e-6);
    assert!((DESKTOP_BAR_WIDTH_METERS - 0.42).abs() < 1e-6);
    let lock = lock_button_uv();
    let settings = settings_button_uv();
    let del = common::bar_sim::delete_button_uv();
    assert!(bar_button_px_rect(DeleteWindow).is_some());
    assert_eq!(hit(lock, false, false, 1), Some(ToggleLock));
    assert_eq!(hit(settings, false, false, 1), Some(ToggleSettings));
    assert_eq!(hit(del, false, false, 1), Some(DeleteWindow));
    assert_eq!(hit(Vec2::new(0.05, 0.10), false, false, 1), None);
    assert_eq!(hit(Vec2::new(0.10, 0.80), false, false, 1), None);
    let lock4 = bar_button_uv_for(ToggleLock, 2);
    let mon4 = monitor_switch_button_uv();
    let settings4 = bar_button_uv_for(ToggleSettings, 2);
    let del4 = bar_button_uv_for(DeleteWindow, 2);
    assert_eq!(hit(lock4, false, false, 3), Some(ToggleLock));
    assert_eq!(hit(mon4, false, false, 3), Some(MonitorSwitch));
    assert_eq!(hit(settings4, false, false, 3), Some(ToggleSettings));
    assert_eq!(hit(del4, false, false, 3), Some(DeleteWindow));
    assert_eq!(hit(mon4, false, false, 0), None);
    assert_eq!(hit(mon4, false, false, 1), None);
    assert_eq!(hit(lock4, true, true, 3), Some(ToggleLock));
    assert_eq!(hit(del4, true, true, 3), Some(DeleteWindow));
    assert_eq!(hit(settings4, true, true, 3), None);
    assert_eq!(hit(mon4, true, true, 3), None);
    for bad in [
        Vec2::new(f32::NAN, 0.1),
        Vec2::new(0.1, f32::INFINITY),
        Vec2::new(-0.01, 0.1),
        Vec2::new(1.01, 0.1),
        Vec2::new(0.1, -0.5),
    ] {
        assert_eq!(hit(bad, false, false, 3), None);
        assert_eq!(hit(bad, true, true, 3), None);
    }
}

#[test]
fn interaction_lock_blocks_desktop_and_keeps_hp_false_p1_16() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(single_monitor());
    let mut t = 0_u64;
    let lock_uv = lock_button_uv();
    let click_cmds = click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    assert!(state.is_window_locked(0));
    assert!(click_cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    assert!(!state.is_settings_open(0));
    let mut laser_visible = false;
    track_laser(&click_cmds, &mut laser_visible);
    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    track_laser(&cmds, &mut laser_visible);
    let center = Vec2::new(0.5, 0.5);
    let hover = desktop_sample(&state, center, 0.0, false);
    t += 11;
    step_locked_idle(&mut state, &cfg, t, hover, &mut cmds, &mut laser_visible);
    let press = desktop_sample(&state, center, 0.9, true);
    for _ in 0..2 {
        t += 11;
        step_locked_idle(&mut state, &cfg, t, press, &mut cmds, &mut laser_visible);
        assert!(target_transform(&cmds, OverlayId::Desktop(0)).is_none());
    }
    let release = desktop_sample(&state, center, 0.0, false);
    t += 11;
    step_locked_idle(&mut state, &cfg, t, release, &mut cmds, &mut laser_visible);
    // Lock icon stays interactive while locked; click-release unlocks.
    let unlock_cmds = click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    assert!(is_bar_interacting(&state));
    assert!(!state.is_window_locked(0));
    assert!(unlock_cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    t += 11;
    let resume = desktop_sample(&state, center, 0.0, false);
    state.tick(&frame(t, resume), &cfg, &mut cmds);
    assert!(is_hovering_desktop(&state, 0));
    assert!(state.is_high_priority_active());
    // Keyboard can still toggle independently once unlocked.
    t += 11;
    toggle_keyboard_missing(&mut state, &cfg, t, &mut cmds);
    assert!(state.keyboard_visible);
    let on_key = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "Enter");
    t += 11;
    state.tick(&frame(t, on_key), &cfg, &mut cmds);
}

#[test]
fn monitor_switch_short_press_cycles_monitor_and_syncs_bar_pose() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let mut all_cmds = click_bar(
        &mut state,
        &cfg,
        0,
        monitor_switch_button_uv(),
        &mut t,
        &mut cmds,
    );
    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    all_cmds.extend_from_slice(&cmds);
    assert!(all_cmds.iter().any(|c| matches!(
        c,
        AppCommand::AttachWindowMonitor {
            window_id: 0,
            monitor_idx: 1,
            ..
        }
    )));
    assert_eq!(state.window(0).unwrap().monitor_idx, 1);
    assert!(all_cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    let win = state.window(0).unwrap();
    let expected = desktop_bar_relative_pose(win.pose, win.size.1);
    let bar_xf = target_transform(&all_cmds, OverlayId::DesktopBar(0))
        .expect("DesktopBar(0) transform must sync after monitor selection");
    assert_affine_close(bar_xf, expected, 1e-4);
    assert_affine_close(win.bar_pose, expected, 1e-4);
}
