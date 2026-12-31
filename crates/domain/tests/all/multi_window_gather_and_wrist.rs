use crate::common;
use common::{bar_sim::*, *};
use domain::*;
use domain::{DesktopBarAction::*, WristButtonAction::*};
use glam::{Affine3A, Vec2, Vec3};
fn tr(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}
fn win(state: &AppState, id: WindowId) -> &DesktopWindowState {
    state.window(id).expect("window")
}
fn place(state: &mut AppState, id: WindowId, pose: Affine3A) {
    let w = state.window_mut(id).expect("window");
    w.pose = pose;
    w.bar_pose = desktop_bar_relative_pose(pose, w.size.1);
}
fn aim_center(state: &AppState, id: WindowId, trigger: f32, grab: bool) -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(win(state, id).pose.transform_point3(Vec3::Z)),
        trigger_value: trigger,
        grab_pressed: grab,
        ..Default::default()
    }
}
fn setup(n: usize) -> (AppConfig, AppState, CommandBuffer, ControllerSample, u64) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    assert_eq!((state.window_count(), state.visible_window_count()), (0, 0));
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    for _ in 0..n {
        tap_wrist_button(&mut state, &cfg, left, AddWindow, &mut t, &mut cmds);
    }
    assert_eq!((state.window_count(), state.visible_window_count()), (n, n));
    (cfg, state, cmds, left, t)
}
fn assert_gather(s: &AppState, o: [Affine3A; 3]) {
    assert_eq!(s.popover, DesktopBarPopover::None);
    assert!(!s.keyboard_visible && s.gather_active);
    assert_eq!(win(s, 1).pose, o[1]);
    assert!(win(s, 1).pre_gather_pose.is_none());
    assert_eq!(win(s, 0).pre_gather_pose, Some(o[0]));
    assert_eq!(win(s, 2).pre_gather_pose, Some(o[2]));
}
#[test]
fn three_windows_with_one_locked_gather_grid_autoclose_and_grip_restore() {
    let (cfg, mut state, mut cmds, left, mut t) = setup(3);
    let orig = [tr(-2.5, 0.2, -2.0), tr(2.5, 0.2, -2.0), tr(0.0, 1.8, -2.5)];
    for (i, p) in orig.into_iter().enumerate() {
        place(&mut state, i as WindowId, p);
    }
    let lock_uv = bar_button_uv_for(ToggleLock, 2);
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    click_bar(&mut state, &cfg, 1, lock_uv, &mut t, &mut cmds);
    assert!(state.is_window_locked(1) && !state.is_window_locked(0) && !state.is_window_locked(2));
    tap_wrist_button(&mut state, &cfg, left, ToggleKeyboard, &mut t, &mut cmds);
    assert!(state.keyboard_visible);
    tap_wrist_button(&mut state, &cfg, left, ResetPose, &mut t, &mut cmds);
    assert_gather(&state, orig);
    tap_wrist_button(&mut state, &cfg, left, ResetPose, &mut t, &mut cmds);
    click_bar(&mut state, &cfg, 0, settings_uv, &mut t, &mut cmds);
    assert_eq!(state.popover, DesktopBarPopover::WindowSettings(0));
    tap_wrist_button(&mut state, &cfg, left, ResetPose, &mut t, &mut cmds);
    assert_gather(&state, orig);
    let (g0, g2) = (win(&state, 0).pose, win(&state, 2).pose);
    assert!(g0.translation.z < 0.0 && g2.translation.z < 0.0);
    assert!(g0.translation.x < g2.translation.x);
    let grab = aim_center(&state, 0, 0.0, true);
    t += 11;
    state.tick(&frame(t, grab), &cfg, &mut cmds);
    assert!(!state.gather_active);
    let target = match state.mode {
        InteractionMode::Grabbing { target, .. } => Some(target),
        _ => None,
    };
    assert_eq!(target, Some(OverlayId::Desktop(0)));
    let (w1, w2) = (win(&state, 1), win(&state, 2));
    assert_eq!((w2.pose, w2.pre_gather_pose), (orig[2], None));
    assert_eq!((w1.pose, w1.pre_gather_pose), (orig[1], None));
}
#[test]
fn locked_window_blocks_desktop_ray_but_allows_bar_unlock_and_delete() {
    let (cfg, mut state, mut cmds, _, mut t) = setup(2);
    place(&mut state, 0, tr(-1.2, 0.0, -1.5));
    place(&mut state, 1, tr(1.2, 0.0, -1.5));
    let lock_uv = bar_button_uv_for(ToggleLock, 2);
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    let del_uv = bar_button_uv_for(DeleteWindow, 2);
    click_bar(&mut state, &cfg, 1, lock_uv, &mut t, &mut cmds);
    let on_locked = aim_center(&state, 1, 0.9, true);
    t += 11;
    state.tick(&frame(t, on_locked), &cfg, &mut cmds);
    assert_locked_passthrough(&cmds);
    let hit = |uv| hit_test_desktop_bar(uv, true, false, 2);
    assert_eq!(hit(settings_uv), None);
    assert_eq!(hit(lock_uv), Some(ToggleLock));
    assert_eq!(hit(del_uv), Some(DeleteWindow));
    click_bar(&mut state, &cfg, 1, lock_uv, &mut t, &mut cmds);
    assert!(!state.is_window_locked(1));
    click_bar(&mut state, &cfg, 1, lock_uv, &mut t, &mut cmds);
    assert!(state.is_window_locked(1));
    let del = click_bar(&mut state, &cfg, 1, del_uv, &mut t, &mut cmds);
    assert!(del.contains(&AppCommand::DetachWindow { window_id: 1 }));
    assert!(state.window(1).is_none() && state.window_count() == 1);
}
#[test]
fn opacity_step_constant_and_quantization_and_slider_drop_save() {
    assert_eq!(OPACITY_STEP_PERCENT, 1);
    for step in [0_u8, 1] {
        for (raw, exp) in [(0, 10), (10, 10), (55, 55), (100, 100), (255, 100)] {
            assert_eq!(quantize_opacity_percent(raw, step), exp);
        }
    }
    for (raw, exp) in [(10, 10), (12, 10), (13, 15), (52, 50), (53, 55)] {
        assert_eq!(quantize_opacity_percent(raw, 5), exp);
    }
    for (raw, exp) in [(97, 95), (98, 100), (100, 100), (255, 100)] {
        assert_eq!(quantize_opacity_percent(raw, 5), exp);
    }
    let (tx, _, tw, _) = OPACITY_SLIDER_TRACK_PX;
    let w = DESKTOP_BAR_TEX_WIDTH as f32;
    let track = |u: f32| opacity_percent_from_uv(Vec2::new(u, 0.5));
    assert_eq!(track(tx as f32 / w), 10);
    assert_eq!(track((tx as f32 + tw as f32 * 0.5) / w), 55);
    assert_eq!(track((tx + tw) as f32 / w), 100);
    assert_eq!(track(0.0), 10);
    assert_eq!(track(1.0), 100);
    assert_eq!(track(f32::NAN), 100);
    let (cfg, mut state, mut cmds) = setup_no_wrist(dual_monitors());
    let mut t = 100_u64;
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    click_bar(&mut state, &cfg, 0, settings_uv, &mut t, &mut cmds);
    let uv = px_rect_center_uv(OPACITY_SLIDER_HIT_PX);
    t += 11;
    let drag = frame(t, bar_sample(&state, 0, uv, 0.9));
    state.tick(&drag, &cfg, &mut cmds);
    let is_alpha = |c: &AppCommand| matches!(c, AppCommand::SetOverlayAlpha { .. });
    assert!(cmds.iter().any(is_alpha));
    t += 11;
    let drop = frame(t, bar_sample(&state, 0, uv, 0.0));
    state.tick(&drop, &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));
    let saved = state.effective_config().display.opacity;
    assert!((saved - 0.55).abs() < 1e-4);
}
#[test]
fn wrist_gaze_hysteresis_gap_passthrough_and_queued_toast_no_auto_expiry() {
    let cfg = wrist_cfg_zero_offset();
    let wrist = wrist_world_transform(Affine3A::IDENTITY, &cfg.wrist);
    let at = |d: f32| Vec3::new(d.to_radians().sin(), 0.0, d.to_radians().cos());
    let vis = |s, d| update_wrist_visibility(s, wrist, at(d), &cfg.wrist);
    assert!(vis(false, 49.0));
    assert!(!vis(false, 51.0));
    assert!(vis(true, 64.0));
    assert!(!vis(true, 66.0));
    let gap = Vec2::new(0.5, 310.0 / 424.0);
    assert!(!is_wrist_opaque_uv(gap));
    assert_eq!(hit_test_wrist(gap), None);
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    let toast = WristToast::low_battery(DeviceRole::Hmd, 15);
    let wrist_on = AppCommand::SetOverlayVisible {
        target: OverlayId::Wrist,
        visible: true,
    };
    let hidden_left = ControllerSample {
        valid: true,
        pose: tr(0.0, 0.0, 0.4),
        ..Default::default()
    };
    let mut inject = wrist_frame(100, hidden_left, ray_missing_all());
    inject.incoming_toast = Some(toast);
    state.tick(&inject, &cfg, &mut cmds);
    assert!(!state.wrist.visible);
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(toast)
    );
    assert!(!cmds.contains(&wrist_on));
    let t0 = 200_u64;
    let visible = wrist_left_facing_hmd();
    let wf = |now| wrist_frame(now, visible, ray_missing_all());
    state.tick(&wf(t0), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(toast)
    );
    let mut toast_shown = cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::WristToast,
        visible: true,
    });
    for step in 1..20_u64 {
        state.tick(&wf(t0 + 11 * step), &cfg, &mut cmds);
        toast_shown |= cmds.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::WristToast,
            visible: true,
        });
    }
    assert!(toast_shown, "queued toast overlay must become visible");
    state.tick(&wf(t0 + 6_000), &cfg, &mut cmds);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(toast)
    );
    state.tick(&wf(t0 + 60_000), &cfg, &mut cmds);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(toast),
        "toast list must not auto-expire on a timer"
    );
    assert!(state.wrist.toast_list.dismiss_visible_slot(0));
    state.tick(&wf(t0 + 60_011), &cfg, &mut cmds);
    assert!(state.wrist.toast_list.is_empty());
}
