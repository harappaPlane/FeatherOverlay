use crate::common::bar_sim::{
    bar_button_uv_for, bar_sample, monitor_switch_button_uv, setup_no_wrist,
};
use crate::common::radial_sim::{aim_plane_px, open_radial, three_monitors};
use crate::common::{frame, ray_missing_all};
use domain::{
    AppCommand, DesktopBarAction, InteractionMode, MonitorLayout, MonitorRect, OverlayId,
    desktop_bar_relative_pose,
};
use glam::{Affine3A, Vec2, Vec3};

fn four_monitors() -> MonitorLayout {
    let r = |left, is_primary| MonitorRect {
        left,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary,
    };
    MonitorLayout::from_monitors(&[r(0, true), r(1920, false), r(3840, false), r(5760, false)])
}

#[test]
fn radial_opens_exactly_at_hold_ms_boundary() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    let mon_uv = monitor_switch_button_uv();
    state.tick(
        &frame(100, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    let hold_ms = cfg.input.radial_hold_ms;
    state.tick(
        &frame(100 + hold_ms - 1, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: false,
            ..
        }
    ));
    state.tick(
        &frame(100 + hold_ms, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: true,
            ..
        }
    ));
}

#[test]
fn radial_pure_vertical_drag_selects_top_and_bottom_sectors() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(four_monitors());
    let mut t = 0_u64;
    let (_base, radial_pose, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    t += 11;
    state.tick(
        &frame(t, aim_plane_px(radial_pose, Vec2::new(0.0, -100.0), 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: true,
            selected: Some(0),
            ..
        }
    ));
    t += 11;
    state.tick(
        &frame(t, aim_plane_px(radial_pose, Vec2::new(0.0, 100.0), 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: true,
            selected: Some(2),
            ..
        }
    ));
    // Pure horizontal right drag checks x * px_per_m scaling.
    t += 11;
    state.tick(
        &frame(t, aim_plane_px(radial_pose, Vec2::new(100.0, 0.0), 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: true,
            selected: Some(1),
            ..
        }
    ));
}

#[test]
fn cancel_while_radial_closed_does_not_emit_bar_pose_transform() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    let mon_uv = monitor_switch_button_uv();
    state.tick(
        &frame(11, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: false,
            ..
        }
    ));
    let mut invalid = bar_sample(&state, 0, mon_uv, 0.9);
    invalid.valid = false;
    state.tick(&frame(22, invalid), &cfg, &mut cmds);
    assert_eq!(state.mode, InteractionMode::Idle);
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(0),
            ..
        }
    )));
}

#[test]
fn clear_bar_interaction_clears_idle_and_other_window_bars() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    let w1 = state
        .add_window(
            Affine3A::from_translation(Vec3::new(0.8, 0.0, 0.0)),
            &mut cmds,
        )
        .expect("window 1");
    assert_eq!(w1, 1);
    let win0 = state.window_mut(0).unwrap();
    win0.pose = Affine3A::from_translation(Vec3::new(-0.8, 0.0, -1.2));
    win0.bar_pose = desktop_bar_relative_pose(win0.pose, win0.size.1);
    let win1 = state.window_mut(1).unwrap();
    win1.pose = Affine3A::from_translation(Vec3::new(0.8, 0.0, -1.2));
    win1.bar_pose = desktop_bar_relative_pose(win1.pose, win1.size.1);

    let lock_uv = bar_button_uv_for(DesktopBarAction::ToggleLock, 3);
    state.tick(
        &frame(11, bar_sample(&state, 0, lock_uv, 0.0)),
        &cfg,
        &mut cmds,
    );
    assert_eq!(
        state.window(0).unwrap().bar.hovered,
        Some(DesktopBarAction::ToggleLock)
    );
    state.tick(&frame(22, ray_missing_all()), &cfg, &mut cmds);
    assert_eq!(state.window(0).unwrap().bar.hovered, None);
    assert!(cmds.contains(&AppCommand::RedrawDesktopBar(0)));

    // Hover window 1, then press MonitorSwitch on window 0: window 1 clears, window 0 stays pressed.
    state.tick(
        &frame(33, bar_sample(&state, 1, lock_uv, 0.0)),
        &cfg,
        &mut cmds,
    );
    assert_eq!(
        state.window(1).unwrap().bar.hovered,
        Some(DesktopBarAction::ToggleLock)
    );
    let mon_uv = monitor_switch_button_uv();
    state.tick(
        &frame(44, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    assert_eq!(
        state.window(0).unwrap().bar.pressed,
        Some(DesktopBarAction::MonitorSwitch)
    );
    assert_eq!(state.window(1).unwrap().bar.hovered, None);
    assert!(cmds.contains(&AppCommand::RedrawDesktopBar(1)));
}
