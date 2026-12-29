use crate::common;

use common::bar_sim::{
    assert_affine_close, bar_sample, monitor_switch_button_uv, setup_no_wrist, target_transform,
    two_monitor_layout,
};
use common::radial_sim::{aim_plane_px, open_radial};
use common::{frame, ray_aimed_at_desktop, ray_missing_all, single_monitor, wrist_frame};
use domain::{
    AppCommand, AppState, ControllerSample, Hand, InteractionMode, MAX_DESKTOP_WINDOWS, OverlayId,
};
use glam::{Affine3A, Vec2};

fn assert_cancelled_restored(
    state: &AppState,
    cmds: &[AppCommand],
    base_pose: Affine3A,
    expected_mon: usize,
) {
    assert!(!matches!(state.mode, InteractionMode::MonitorRadial { .. }));
    assert_eq!(state.window(0).unwrap().monitor_idx, expected_mon);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
    if let Some(xf) = target_transform(cmds, OverlayId::DesktopBar(0)) {
        assert_affine_close(xf, base_pose, 1e-4);
    }
}

#[test]
fn radial_claims_high_priority_hand_and_blocks_opposite_hand_steal() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let mon_uv = monitor_switch_button_uv();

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
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            hand: Hand::Right,
            radial_open: false,
            ..
        }
    ));
    assert_eq!(state.high_priority_hand(), Some(Hand::Right));

    let mut left_steal = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    (left_steal.trigger_value, left_steal.grab_pressed) = (0.9, true);
    let mut radial_pose = None;
    for _ in 0..35 {
        t += 11;
        let right = bar_sample(&state, 0, mon_uv, 0.9);
        state.tick(&wrist_frame(t, left_steal, right), &cfg, &mut cmds);
        assert_eq!(state.active_hand, Hand::Right);
        assert_eq!(state.high_priority_hand(), Some(Hand::Right));
        if let InteractionMode::MonitorRadial {
            radial_open: true,
            radial_pose: p,
            ..
        } = state.mode
        {
            radial_pose = Some(p);
            break;
        }
    }
    let radial = radial_pose.expect("radial opened despite opposite hand");
    t += 11;
    let down = aim_plane_px(radial, Vec2::new(0.0, 120.0), 0.9);
    state.tick(&wrist_frame(t, left_steal, down), &cfg, &mut cmds);
    assert_eq!(state.active_hand, Hand::Right);
    assert!(matches!(
        state.mode,
        InteractionMode::MonitorRadial {
            hand: Hand::Right,
            selected: Some(1),
            ..
        }
    ));
}

#[test]
fn radial_cancels_on_lock_delete_hide_and_hot_unplug() {
    let down = Vec2::new(0.0, 120.0);

    // Window lock.
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    state.window_mut(0).unwrap().locked = true;
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    assert_cancelled_restored(&state, &cmds, base, 0);

    // Window delete.
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (_, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    state.windows[0] = None;
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    assert!(!matches!(state.mode, InteractionMode::MonitorRadial { .. }));

    // Desktop hide.
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    let mut hide = aim_plane_px(radial, down, 0.9);
    hide.toggle_overlay = true;
    t += 11;
    state.tick(&frame(t, hide), &cfg, &mut cmds);
    assert!(!state.desktop_visible);
    assert_cancelled_restored(&state, &cmds, base, 0);

    // Monitor hot-unplug dropping monitor_count from 2 to 1.
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    state.remap_window_monitors(single_monitor(), [None; MAX_DESKTOP_WINDOWS]);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    assert_cancelled_restored(&state, &cmds, base, 0);
}

#[test]
fn radial_cancels_on_invalid_unsampled_and_non_finite_input() {
    type Case = (&'static str, fn(&mut ControllerSample));
    let cases: [Case; 3] = [
        ("invalid", |c| c.valid = false),
        ("unsampled", |c| c.actions_sampled = false),
        ("nan_trigger", |c| c.trigger_value = f32::NAN),
    ];
    let down = Vec2::new(0.0, 120.0);
    for (name, corrupt) in cases {
        let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
        let mut t = 0_u64;
        let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
        t += 11;
        state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::MonitorRadial {
                selected: Some(1),
                ..
            }
        ));
        let mut bad = aim_plane_px(radial, down, 0.9);
        corrupt(&mut bad);
        t += 11;
        state.tick(&frame(t, bad), &cfg, &mut cmds);
        assert!(
            !matches!(state.mode, InteractionMode::MonitorRadial { .. }),
            "case={name} stayed in MonitorRadial: {:?}",
            state.mode
        );
        assert_cancelled_restored(&state, &cmds, base, 0);
        t += 11;
        state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    }

    // Non-finite controller pose clears selection safely without switching or panicking.
    let (cfg, mut state, mut cmds) = setup_no_wrist(two_monitor_layout());
    let mut t = 0_u64;
    let (base, radial, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
    t += 11;
    state.tick(&frame(t, aim_plane_px(radial, down, 0.9)), &cfg, &mut cmds);
    let mut nan_pose = aim_plane_px(radial, down, 0.9);
    nan_pose.pose.translation.x = f32::NAN;
    t += 11;
    state.tick(&frame(t, nan_pose), &cfg, &mut cmds);
    assert!(
        !matches!(
            state.mode,
            InteractionMode::MonitorRadial {
                selected: Some(_),
                ..
            }
        ),
        "non-finite pose must not keep a sector selected"
    );
    nan_pose.trigger_value = 0.0;
    t += 11;
    state.tick(&frame(t, nan_pose), &cfg, &mut cmds);
    assert_cancelled_restored(&state, &cmds, base, 0);
}
