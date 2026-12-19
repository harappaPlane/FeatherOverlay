mod common;

use common::bar_sim::{
    assert_affine_close, click_bar, desktop_sample, is_bar_interacting, is_grabbing_desktop,
    is_hovering_desktop, picker_row_uv, rect_center, setup_no_wrist, step_locked_idle,
    target_transform, toggle_keyboard_missing, track_laser, two_monitor_layout,
};
use common::{aim_at_keyboard_key, frame, ray_missing_all, single_monitor};
use domain::DesktopBarAction::{SelectMonitor, ToggleLock, ToggleMonitorPicker};
use domain::{
    AppCommand, DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS, KeyboardLayoutKind,
    LAUNCHER_BUTTONS, LOCK_BUTTON_RECT, MONITOR_BUTTON_RECT, OverlayId, PICKER_ROW_HEIGHT,
    PICKER_U_MAX, PICKER_U_MIN, PICKER_V_START, WristButtonAction, desktop_bar_relative_pose,
    hit_test_desktop_bar as hit,
};
use glam::Vec2;

#[test]
fn non_hover_grab_is_ignored_p1_15() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(single_monitor());
    let mut away = ray_missing_all();
    away.grab_pressed = true;
    state.tick(&frame(10, away), &cfg, &mut cmds);
    assert!(!is_grabbing_desktop(&state));
    assert!(target_transform(&cmds, OverlayId::Desktop).is_none());
    for now in [21_u64, 32, 43] {
        state.tick(&frame(now, away), &cfg, &mut cmds);
        assert!(!is_grabbing_desktop(&state));
        assert!(target_transform(&cmds, OverlayId::Desktop).is_none());
    }
    // Rising edge was consumed while missing; holding grab while aiming must not grab.
    let on_desktop = desktop_sample(&state, Vec2::new(0.5, 0.5), 0.0, true);
    state.tick(&frame(54, on_desktop), &cfg, &mut cmds);
    assert!(!is_grabbing_desktop(&state));
    assert!(target_transform(&cmds, OverlayId::Desktop).is_none());
}

#[test]
fn hover_grab_starts_and_syncs_desktop_bar_pose() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(single_monitor());
    let mut c = desktop_sample(&state, Vec2::new(0.5, 0.5), 0.0, true);
    state.tick(&frame(10, c), &cfg, &mut cmds);
    assert!(is_grabbing_desktop(&state));
    let before_bar = state.desktop_bar_pose;
    c.pose.translation.x += 0.12;
    c.pose.translation.y += 0.04;
    state.tick(&frame(21, c), &cfg, &mut cmds);
    assert!(is_grabbing_desktop(&state));
    let dt_xf = target_transform(&cmds, OverlayId::Desktop).expect("Desktop transform while grab");
    let bar_xf = target_transform(&cmds, OverlayId::DesktopBar).expect("DesktopBar transform");
    let height = state.desktop_dimensions().1;
    let expected = desktop_bar_relative_pose(state.desktop_pose, height);
    assert_affine_close(dt_xf, state.desktop_pose, 1e-4);
    assert_affine_close(bar_xf, state.desktop_bar_pose, 1e-4);
    assert_affine_close(state.desktop_bar_pose, expected, 1e-4);
    assert!((state.desktop_bar_pose.translation - before_bar.translation).length() > 1e-3);
    let fallback = desktop_bar_relative_pose(state.desktop_pose, 0.7);
    for bad_h in [f32::NAN, 0.0, -0.2] {
        let pose = desktop_bar_relative_pose(state.desktop_pose, bad_h);
        assert_affine_close(pose, fallback, 1e-5);
    }
    let taller = desktop_bar_relative_pose(state.desktop_pose, height + 0.2);
    assert!((taller.translation - expected.translation).length() > 1e-3);
}

#[test]
fn hit_test_desktop_bar_lock_and_passthrough() {
    assert!((DESKTOP_BAR_ASPECT_RATIO - 1.5).abs() < 1e-6);
    assert!((DESKTOP_BAR_WIDTH_METERS - 0.36).abs() < 1e-6);
    let lock = rect_center(LOCK_BUTTON_RECT);
    let monitor = rect_center(MONITOR_BUTTON_RECT);
    let row = |i: usize| {
        Vec2::new(
            (PICKER_U_MIN + PICKER_U_MAX) * 0.5,
            PICKER_V_START + PICKER_ROW_HEIGHT * (i as f32 + 0.5),
        )
    };
    assert_eq!(hit(lock, false, false, 3), Some(ToggleLock));
    assert_eq!(hit(monitor, false, false, 3), Some(ToggleMonitorPicker));
    assert_eq!(hit(Vec2::new(0.70, 0.10), false, false, 3), None);
    assert_eq!(hit(Vec2::new(0.10, 0.80), false, false, 3), None);
    for i in 0..3 {
        assert_eq!(hit(row(i), false, true, 3), Some(SelectMonitor(i)));
    }
    assert_eq!(hit(row(3), false, true, 3), None);
    assert_eq!(hit(row(0), false, true, 0), None);
    assert_eq!(hit(lock, true, true, 3), Some(ToggleLock));
    assert_eq!(hit(monitor, true, true, 3), None);
    assert_eq!(hit(row(0), true, true, 3), None);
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
fn interaction_lock_blocks_desktop_and_keyboard_and_keeps_hp_false_p1_16() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(single_monitor());
    let mut t = 0_u64;
    let lock_uv = rect_center(LOCK_BUTTON_RECT);
    let click_cmds = click_bar(&mut state, &cfg, lock_uv, &mut t, &mut cmds);
    assert!(state.is_interaction_locked());
    assert!(click_cmds.contains(&AppCommand::RedrawDesktopBar));
    assert!(click_cmds.contains(&AppCommand::ReleaseAllInputs));
    assert!(!state.desktop_bar.picker_open);
    let mut laser_visible = false;
    track_laser(&click_cmds, &mut laser_visible);
    t += 11;
    toggle_keyboard_missing(&mut state, &cfg, t, &mut cmds);
    track_laser(&cmds, &mut laser_visible);
    assert!(
        state.keyboard_visible,
        "keyboard must be visible for lock test"
    );
    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    track_laser(&cmds, &mut laser_visible);
    // Locked: aiming at Desktop center with trigger + grab is fully pass-through.
    let center = Vec2::new(0.5, 0.5);
    let hover = desktop_sample(&state, center, 0.0, false);
    t += 11;
    step_locked_idle(&mut state, &cfg, t, hover, &mut cmds, &mut laser_visible);
    let press = desktop_sample(&state, center, 0.9, true);
    for _ in 0..2 {
        t += 11;
        step_locked_idle(&mut state, &cfg, t, press, &mut cmds, &mut laser_visible);
        assert!(target_transform(&cmds, OverlayId::Desktop).is_none());
    }
    let release = desktop_sample(&state, center, 0.0, false);
    t += 11;
    step_locked_idle(&mut state, &cfg, t, release, &mut cmds, &mut laser_visible);
    // Locked: keyboard key press is ignored as well.
    let mut on_key = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "Enter");
    on_key.trigger_value = 0.9;
    t += 11;
    step_locked_idle(&mut state, &cfg, t, on_key, &mut cmds, &mut laser_visible);
    on_key.trigger_value = 0.0;
    t += 11;
    step_locked_idle(&mut state, &cfg, t, on_key, &mut cmds, &mut laser_visible);
    // Hide keyboard before clicking the lock icon again.
    t += 11;
    toggle_keyboard_missing(&mut state, &cfg, t, &mut cmds);
    assert!(!state.keyboard_visible);
    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    // Lock icon stays interactive while locked; click-release unlocks.
    let unlock_cmds = click_bar(&mut state, &cfg, lock_uv, &mut t, &mut cmds);
    assert!(is_bar_interacting(&state));
    assert!(!state.is_interaction_locked());
    assert!(unlock_cmds.contains(&AppCommand::RedrawDesktopBar));
    // Unlocked: desktop hover resumes high-priority interaction.
    t += 11;
    let resume = desktop_sample(&state, center, 0.0, false);
    state.tick(&frame(t, resume), &cfg, &mut cmds);
    assert!(is_hovering_desktop(&state));
    assert!(state.is_high_priority_active());
}

#[test]
fn monitor_picker_selects_monitor_and_closes() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let monitor_uv = rect_center(MONITOR_BUTTON_RECT);
    let open_cmds = click_bar(&mut state, &cfg, monitor_uv, &mut t, &mut cmds);
    assert!(state.desktop_bar.picker_open);
    assert!(open_cmds.contains(&AppCommand::RedrawDesktopBar));
    let select_cmds = click_bar(&mut state, &cfg, picker_row_uv(1), &mut t, &mut cmds);
    let mut all_cmds = select_cmds;
    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    all_cmds.extend_from_slice(&cmds);
    assert!(all_cmds.contains(&AppCommand::SwitchMonitor { index: 1 }));
    assert_eq!(state.current_monitor_idx, 1);
    assert!(!state.desktop_bar.picker_open);
    assert!(all_cmds.contains(&AppCommand::RedrawDesktopBar));
    let expected = desktop_bar_relative_pose(state.desktop_pose, state.desktop_dimensions().1);
    let bar_xf = target_transform(&all_cmds, OverlayId::DesktopBar)
        .expect("DesktopBar transform must sync after monitor selection");
    assert_affine_close(bar_xf, expected, 1e-4);
    assert_affine_close(state.desktop_bar_pose, expected, 1e-4);
}

#[test]
fn wrist_launcher_excludes_switch_monitor() {
    assert_eq!(LAUNCHER_BUTTONS.len(), 4);
    assert!(
        LAUNCHER_BUTTONS
            .iter()
            .all(|b| b.action != WristButtonAction::SwitchMonitor)
    );
    for expected in [
        WristButtonAction::ToggleDesktop,
        WristButtonAction::ResetPose,
        WristButtonAction::ToggleKeyboard,
        WristButtonAction::ToggleQuickSettings,
    ] {
        assert!(LAUNCHER_BUTTONS.iter().any(|b| b.action == expected));
    }
}
