use crate::common::gaze_spawn_support::{
    DIST, affine_close, assert_basis_eq, assert_orthonormal, cfg, pose, pulse, qpose, tick, vclose,
};
use crate::common::single_monitor;
use domain::math;
use domain::{AppState, ControllerSample, new_command_buffer};
use glam::{Quat, Vec3};

#[test]
fn add_window_supine_places_overhead_and_keeps_bar_keyboard_beneath() {
    let cfg = cfg();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let hmd_pos = Vec3::new(0.0, 1.6, 0.0);
    let hmd = pose(qpose(90.0, 20.0, 0.0), hmd_pos);
    let id0 = state.add_window(hmd, &mut cmds).unwrap();
    let base = math::hmd_front_pose(hmd, DIST);
    assert!(affine_close(state.window(id0).unwrap().pose, base));
    assert!(vclose(
        Vec3::from(base.translation),
        hmd_pos + Vec3::Y * DIST
    ));
    assert!(vclose(Vec3::from(base.matrix3.z_axis), Vec3::NEG_Y));

    let id1 = state.add_window(hmd, &mut cmds).unwrap();
    let p1 = state.window(id1).unwrap().pose;
    assert_basis_eq(p1, base);
    let local = base.inverse().transform_point3(p1.translation.into());
    assert!(
        local.x.abs() + local.y.abs() > 1e-3,
        "local offset {local:?}"
    );
    let fwd = -Vec3::from(hmd.matrix3.z_axis);
    let gaze_dist = (Vec3::from(p1.translation) - hmd_pos).dot(fwd);
    assert!(((gaze_dist - DIST).abs() - local.z.abs()).abs() <= 1e-3);

    let mut t = 0;
    tick(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        hmd,
        ControllerSample::default(),
    );
    let win0 = *state.window(id0).unwrap();
    let bar_local = win0
        .pose
        .inverse()
        .transform_point3(win0.bar_pose.translation.into());
    assert!(
        bar_local.y < 0.0 && bar_local.z > 0.0,
        "bar local {bar_local:?}"
    );
    let show = ControllerSample {
        toggle_keyboard: true,
        ..Default::default()
    };
    pulse(&mut state, &cfg, &mut cmds, &mut t, hmd, show);
    assert!(state.keyboard_visible);
    let kb_local = win0
        .pose
        .inverse()
        .transform_point3(state.keyboard_pose.translation.into());
    assert!(
        kb_local.y < 0.0 && kb_local.z > 0.0,
        "kb local {kb_local:?}"
    );
    assert_orthonormal(state.keyboard_pose);
    let kb_front = Vec3::from(state.keyboard_pose.matrix3.z_axis);
    let to_hmd = (hmd_pos - Vec3::from(state.keyboard_pose.translation)).normalize();
    assert!(kb_front.dot(to_hmd) > 0.7, "keyboard does not face HMD");
    let local_front = win0.pose.inverse().transform_vector3(kb_front);
    assert!(
        local_front.y > 0.3,
        "keyboard normal not tilted upward: {local_front:?}"
    );
}

#[test]
fn reset_pose_supine_moves_single_and_gather_windows_overhead_and_cancel_restores() {
    let cfg = cfg();
    let upright = pose(Quat::IDENTITY, Vec3::new(0.0, 1.6, 0.0));
    let supine_pos = Vec3::new(0.1, 1.7, 0.0);
    let supine = pose(qpose(90.0, 25.0, 0.0), supine_pos);
    let expected = math::hmd_front_pose(supine, DIST);
    let reset = ControllerSample {
        reset_overlay_pose: true,
        ..Default::default()
    };
    let mut cmds = new_command_buffer();
    let mut state = AppState::new(cfg, single_monitor());
    let mut t = 0;
    state.add_window(upright, &mut cmds).unwrap();
    pulse(&mut state, &cfg, &mut cmds, &mut t, supine, reset);
    assert!(affine_close(state.window(0).unwrap().pose, expected));

    let mut cmds = new_command_buffer();
    let mut state = AppState::new(cfg, single_monitor());
    let mut t = 0;
    state.add_window(upright, &mut cmds).unwrap();
    state.add_window(upright, &mut cmds).unwrap();
    let orig = [state.window(0).unwrap().pose, state.window(1).unwrap().pose];
    pulse(&mut state, &cfg, &mut cmds, &mut t, supine, reset);
    assert!(state.gather_active);
    for id in 0..2 {
        let pose = state.window(id).unwrap().pose;
        let to_hmd = (supine_pos - Vec3::from(pose.translation)).normalize();
        assert!(pose.translation.y > supine_pos.y + 0.5, "not overhead");
        assert!(
            Vec3::from(pose.matrix3.z_axis).dot(to_hmd) > 0.9,
            "not facing viewer"
        );
        assert_orthonormal(pose);
    }
    pulse(&mut state, &cfg, &mut cmds, &mut t, supine, reset);
    assert!(!state.gather_active);
    for (id, old) in orig.iter().enumerate() {
        assert!(affine_close(state.window(id as u8).unwrap().pose, *old));
    }
}

#[test]
fn hide_reshow_preserves_saved_world_pose_instead_of_new_gaze() {
    let cfg = cfg();
    let upright = pose(Quat::IDENTITY, Vec3::new(0.0, 1.6, 0.0));
    let supine = pose(qpose(90.0, 0.0, 0.0), Vec3::new(0.2, 1.7, 0.0));
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut t = 0;
    let id = state.add_window(upright, &mut cmds).unwrap();
    let saved = state.window(id).unwrap().pose;
    let toggle = ControllerSample {
        toggle_overlay: true,
        ..Default::default()
    };
    pulse(&mut state, &cfg, &mut cmds, &mut t, upright, toggle);
    assert!(!state.is_desktop_visible());
    pulse(&mut state, &cfg, &mut cmds, &mut t, supine, toggle);
    assert!(state.is_desktop_visible());
    let restored = state.window(id).unwrap().pose;
    assert!(affine_close(restored, saved));
    assert!(!affine_close(restored, math::hmd_front_pose(supine, DIST)));
}
