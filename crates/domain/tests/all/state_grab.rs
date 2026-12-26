use crate::common;

use common::{dual_monitors, frame};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, DEFAULT_OVERLAY_DISTANCE, Hand,
    InteractionMode, MonitorLayout, OverlayId, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

#[test]
fn grab_no_warp_distance_clamping_and_pose_restore() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    // Start grab from z = 0.3 -> initial distance = 1.8m (no warp!)
    let mut c = ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, 0.3)),
        grab_pressed: true,
        stick: Vec2::new(0.0, 1.0),
        ..Default::default()
    };
    state.tick(&frame(10, c), &cfg, &mut cmds);
    match state.mode {
        InteractionMode::Grabbing {
            hand, current_dist, ..
        } => {
            assert_eq!(hand, Hand::Right);
            assert!((current_dist - 1.8).abs() < 0.05);
        }
        other => panic!("expected Grabbing, got {other:?}"),
    }
    assert!(
        !cmds
            .iter()
            .any(|x| matches!(x, AppCommand::MouseWheel { .. }))
    );

    // Push stick forward until clamped at grab_max_distance (4.0m)
    for i in 0..300 {
        state.tick(&frame(20 + i * 11, c), &cfg, &mut cmds);
    }
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing { current_dist, .. } if (current_dist - 4.0).abs() < 1e-4
    ));

    // Pull stick back until clamped at grab_min_distance (0.3m)
    c.stick.y = -1.0;
    for i in 0..400 {
        state.tick(&frame(3500 + i * 11, c), &cfg, &mut cmds);
    }
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing { current_dist, .. } if (current_dist - 0.3).abs() < 1e-4
    ));

    c.grab_pressed = false;
    state.tick(&frame(8000, c), &cfg, &mut cmds);
    let grabbed_pose = state.window(0).unwrap().pose;

    // Hide & show restores grabbed_pose
    c.toggle_overlay = true;
    state.tick(&frame(8010, c), &cfg, &mut cmds);
    assert!(!state.is_desktop_visible());
    assert_eq!(state.mode, InteractionMode::Hidden);
    c.toggle_overlay = false;
    state.tick(&frame(8020, c), &cfg, &mut cmds);
    c.toggle_overlay = true;
    state.tick(&frame(8030, c), &cfg, &mut cmds);
    assert!(state.is_desktop_visible());
    assert_eq!(state.window(0).unwrap().pose, grabbed_pose);
    c.toggle_overlay = false;
    state.tick(&frame(8040, c), &cfg, &mut cmds);

    // reset_overlay_pose returns overlay to HMD front
    c.reset_overlay_pose = true;
    state.tick(&frame(8050, c), &cfg, &mut cmds);
    assert!((state.window(0).unwrap().pose.translation.z + DEFAULT_OVERLAY_DISTANCE).abs() < 1e-4);
}

#[test]
fn monitor_switch_wrap_around_and_empty_edge_cases() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    let mut c = ControllerSample {
        valid: true,
        switch_monitor: true,
        ..Default::default()
    };
    state.tick(&frame(10, c), &cfg, &mut cmds);
    assert_eq!(state.window(0).unwrap().monitor_idx, 1);
    assert!(cmds.iter().any(|x| matches!(
        x,
        AppCommand::AttachWindowMonitor {
            window_id: 0,
            monitor_idx: 1,
            ..
        }
    )));
    assert!(cmds.iter().any(|x| matches!(
        x,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(0),
            ..
        }
    )));

    c.switch_monitor = false;
    state.tick(&frame(20, c), &cfg, &mut cmds);
    c.switch_monitor = true;
    state.tick(&frame(30, c), &cfg, &mut cmds);
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);

    // 0-monitor safety
    state.set_monitor_layout(MonitorLayout::default());
    c.switch_monitor = false;
    state.tick(&frame(40, c), &cfg, &mut cmds);
    c.switch_monitor = true;
    state.tick(&frame(50, c), &cfg, &mut cmds);
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
}
