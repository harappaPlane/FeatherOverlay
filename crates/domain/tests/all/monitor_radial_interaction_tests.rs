use crate::common;

use common::bar_sim::{
    assert_affine_close, bar_button_uv_for, bar_sample, click_bar, monitor_switch_button_uv,
    setup_no_wrist, target_transform,
};
use common::radial_sim::{aim_plane_px, has_attach, has_haptic, open_radial, three_monitors};
use common::{frame, ray_missing_all};
use domain::{
    AppCommand, DESKTOP_BAR_TEX_WIDTH, DesktopBarAction, HapticKind, InteractionMode, OverlayId,
    RADIAL_SHORT_PRESS_MARGIN_PX, RADIAL_Z_OFFSET_M,
};
use glam::Vec2;

#[test]
fn short_press_cycles_monitors_and_cancels_when_released_outside_margin() {
    let (mut cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    cfg.input.haptics_enabled = true;
    let mon_uv = monitor_switch_button_uv();
    let mut t = 0_u64;

    for expected in [1_usize, 2, 0] {
        t += 11;
        state.tick(
            &frame(t, bar_sample(&state, 0, mon_uv, 0.0)),
            &cfg,
            &mut cmds,
        );
        t += 11;
        state.tick(
            &frame(t, bar_sample(&state, 0, mon_uv, 0.9)),
            &cfg,
            &mut cmds,
        );
        t += 55;
        state.tick(
            &frame(t, bar_sample(&state, 0, mon_uv, 0.0)),
            &cfg,
            &mut cmds,
        );
        assert_eq!(state.window(0).unwrap().monitor_idx, expected);
        assert!(has_attach(&cmds, expected));
        assert!(has_haptic(&cmds, HapticKind::ButtonConfirm));
    }

    // Releasing far beyond button edge + RADIAL_SHORT_PRESS_MARGIN_PX cancels without switching.
    let bar_pose = state.window(0).unwrap().bar_pose;
    t += 11;
    state.tick(
        &frame(t, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    let far_uv = Vec2::new(
        (314.0 + RADIAL_SHORT_PRESS_MARGIN_PX + 24.0) / DESKTOP_BAR_TEX_WIDTH as f32,
        mon_uv.y,
    );
    t += 44;
    state.tick(
        &frame(t, bar_sample(&state, 0, far_uv, 0.0)),
        &cfg,
        &mut cmds,
    );
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
    assert!(!has_attach(&cmds, 1));
    assert_affine_close(state.window(0).unwrap().bar_pose, bar_pose, 1e-5);
}

#[test]
fn long_press_opens_radial_closes_popover_tracks_off_quad_and_throttles_haptics() {
    let (mut cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    cfg.input.haptics_enabled = true;
    let mut t = 0_u64;
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 3);
    click_bar(&mut state, &cfg, 0, settings_uv, &mut t, &mut cmds);
    assert!(state.is_settings_open(0));

    let (base_bar_pose, radial_pose, open_cmds) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    assert!(!state.is_settings_open(0));
    assert!(has_haptic(&open_cmds, HapticKind::HoverTick));
    assert!(open_cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    let xf = target_transform(&open_cmds, OverlayId::DesktopBar(0)).expect("radial bar transform");
    assert_affine_close(xf, radial_pose, 1e-4);
    let z_shift = base_bar_pose
        .inverse()
        .transform_point3(radial_pose.translation.into())
        .z;
    assert!((z_shift - RADIAL_Z_OFFSET_M).abs() < 1e-4);

    // Track far past the overlay quad edges (800px away on the radial plane) -> sector 1.
    let far = Vec2::new(800.0, 200.0);
    t += 11;
    state.tick(
        &frame(t, aim_plane_px(radial_pose, far, 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            selected: Some(1),
            ..
        }
    ));
    assert!(has_haptic(&cmds, HapticKind::HoverTick));
    assert!(cmds.contains(&AppCommand::RedrawDesktopBar(0)));

    // Holding on the same sector suppresses redundant HoverTick and redraws.
    let same = Vec2::new(820.0, 210.0);
    t += 11;
    state.tick(
        &frame(t, aim_plane_px(radial_pose, same, 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(!has_haptic(&cmds, HapticKind::HoverTick));
    assert!(!cmds.contains(&AppCommand::RedrawDesktopBar(0)));

    // Release on sector 1 switches monitor and restores bar_pose.
    t += 11;
    state.tick(
        &frame(t, aim_plane_px(radial_pose, same, 0.0)),
        &cfg,
        &mut cmds,
    );
    assert_eq!(state.window(0).unwrap().monitor_idx, 1);
    assert!(has_attach(&cmds, 1));
    assert!(has_haptic(&cmds, HapticKind::ButtonConfirm));
    let restored = target_transform(&cmds, OverlayId::DesktopBar(0)).expect("restored bar_pose");
    assert_affine_close(restored, base_bar_pose, 1e-4);
}

#[test]
fn radial_deadzone_cancel_same_monitor_noop_and_custom_config() {
    let (mut cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    cfg.input.haptics_enabled = true;
    cfg.input.radial_hold_ms = 120;
    cfg.input.radial_deadzone_px = 100;
    let mut t = 0_u64;

    // Deadzone cancel inside custom 100px deadzone.
    let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    let inside = Vec2::new(0.0, -85.0);
    for trig in [0.9_f32, 0.0] {
        t += 11;
        state.tick(
            &frame(t, aim_plane_px(radial, inside, trig)),
            &cfg,
            &mut cmds,
        );
        if trig > 0.0 {
            assert!(matches!(
                state.mode,
                InteractionMode::MonitorRadial { selected: None, .. }
            ));
        }
    }
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
    assert!(!has_attach(&cmds, 0));
    assert!(cmds.contains(&AppCommand::RedrawDesktopBar(0)));
    let restored = target_transform(&cmds, OverlayId::DesktopBar(0)).expect("restored bar_pose");
    assert_affine_close(restored, base, 1e-4);

    // Releasing on current monitor sector (0) restores bar_pose without AttachWindowMonitor.
    let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    let top = Vec2::new(0.0, -140.0);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, top, 0.9)), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            selected: Some(0),
            ..
        }
    ));
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, top, 0.0)), &cfg, &mut cmds);
    assert!(!has_attach(&cmds, 0));
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
    assert!(has_haptic(&cmds, HapticKind::ButtonConfirm));
    let restored = target_transform(&cmds, OverlayId::DesktopBar(0)).expect("restored bar_pose");
    assert_affine_close(restored, base, 1e-4);
    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
}
