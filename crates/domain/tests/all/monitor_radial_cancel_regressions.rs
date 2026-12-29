use crate::common;

use common::bar_sim::{assert_affine_close, setup_no_wrist, target_transform, two_monitor_layout};
use common::frame;
use common::radial_sim::{aim_plane_px, open_radial, three_monitors};
use domain::{AppCommand, InteractionMode, MAX_DESKTOP_WINDOWS, OverlayId};
use glam::Vec2;

#[test]
fn radial_cancels_and_syncs_bar_pose_on_remap_to_three_monitors() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (_, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    let down = Vec2::new(0.0, 120.0);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            radial_open: true,
            ..
        }
    ));

    state.remap_window_monitors(three_monitors(), [None; MAX_DESKTOP_WINDOWS]);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);

    assert!(!matches!(state.mode, InteractionMode::MonitorRadial { .. }));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
    let expected = state.window(0).unwrap().bar_pose;
    let xf = target_transform(&cmds, OverlayId::DesktopBar(0))
        .expect("remap must emit updated DesktopBar(0) transform");
    assert_affine_close(xf, expected, 1e-4);
}

#[test]
fn radial_cancels_and_syncs_bar_pose_on_diagonal_meters_reload() {
    let (mut cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (_, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    let down = Vec2::new(0.0, 120.0);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    let before_bar = state.window(0).unwrap().bar_pose;

    cfg.display.diagonal_meters = 2.0;
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);

    assert!(!matches!(state.mode, InteractionMode::MonitorRadial { .. }));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
    let expected = state.window(0).unwrap().bar_pose;
    assert!((expected.translation - before_bar.translation).length() > 1e-3);
    let last_xf = cmds
        .iter()
        .rev()
        .find_map(|c| match c {
            AppCommand::SetOverlayTransform {
                target: OverlayId::DesktopBar(0),
                transform,
            } => Some(*transform),
            _ => None,
        })
        .expect("diagonal reload must emit updated DesktopBar(0) transform");
    assert_affine_close(last_xf, expected, 1e-4);
}

#[test]
fn radial_cancels_and_syncs_bar_pose_on_reset_overlay_pose() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (_, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    let down = Vec2::new(0.0, 120.0);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);

    let mut reset = aim_plane_px(radial, down, 0.9);
    reset.reset_overlay_pose = true;
    t += 11;
    state.tick(&frame(t, reset), &cfg, &mut cmds);

    assert!(!matches!(state.mode, InteractionMode::MonitorRadial { .. }));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
    let expected = state.window(0).unwrap().bar_pose;
    let xf = target_transform(&cmds, OverlayId::DesktopBar(0))
        .expect("reset_overlay_pose must emit updated DesktopBar(0) transform");
    assert_affine_close(xf, expected, 1e-4);
}
