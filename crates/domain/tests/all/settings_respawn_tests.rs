use crate::common::gaze_spawn_support::{affine_close, pose, qpose};
use crate::common::{
    aim_at_wrist_button, ray_missing_all, single_monitor, wrist_cfg_zero_offset,
    wrist_left_facing_hmd,
};
use domain::settings::{SETTINGS_DEFAULT_WIDTH_METERS, SETTINGS_SPAWN_DISTANCE_METERS};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, FrameInput, OverlayId,
    WristButtonAction, math, new_command_buffer,
};
use glam::{Affine3A, Vec3};

fn hmd_pose(yaw_deg: f32, pos: Vec3) -> Affine3A {
    pose(qpose(0.0, yaw_deg, 0.0), pos)
}

fn frame_at(
    now_ms: u64,
    hmd_pose: Affine3A,
    left: ControllerSample,
    right: ControllerSample,
) -> FrameInput {
    FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        hmd_pose,
        left,
        right,
        ..Default::default()
    }
}

fn tick_at(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    hmd_pose: Affine3A,
    left: ControllerSample,
    t: &mut u64,
) {
    *t += 11;
    let input = frame_at(*t, hmd_pose, left, ray_missing_all());
    state.tick(&input, cfg, cmds);
}

fn tap_toggle_settings(
    state: &mut AppState,
    cfg: &AppConfig,
    hmd_pose: Affine3A,
    left: ControllerSample,
    t: &mut u64,
    cmds: &mut CommandBuffer,
) -> Vec<AppCommand> {
    let wrist_world = domain::wrist::wrist_world_transform(left.pose, &cfg.wrist);
    let mut right = aim_at_wrist_button(wrist_world, cfg, WristButtonAction::ToggleSettings);
    let mut recorded = Vec::new();
    for trigger in [0.9_f32, 0.0] {
        right.trigger_value = trigger;
        *t += 20;
        state.tick(&frame_at(*t, hmd_pose, left, right), cfg, cmds);
        recorded.extend_from_slice(cmds);
    }
    recorded
}

fn emitted_transform(cmds: &[AppCommand], expected: Affine3A) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::SetOverlayTransform {
                target: OverlayId::Settings,
                transform,
            } if affine_close(*transform, expected)
        )
    })
}

fn emitted_width(cmds: &[AppCommand], expected: f32) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::SetOverlayWidth {
                target: OverlayId::Settings,
                width_meters,
            } if (*width_meters - expected).abs() < 1e-6
        )
    })
}

fn rig_at(hmd: Affine3A) -> (AppConfig, AppState, CommandBuffer, ControllerSample, u64) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let t = 100_u64;
    state.tick(&frame_at(t, hmd, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(
        state.wrist.visible,
        "rig wrist must be visible at spawn pose"
    );
    (cfg, state, cmds, left, t)
}

#[test]
fn reopen_after_hmd_move_recomputes_settings_pose_from_new_hmd() {
    let pose_a = hmd_pose(0.0, Vec3::new(0.02, 0.04, 0.01));
    let pose_b = hmd_pose(32.0, Vec3::new(0.12, 0.08, 0.06));
    let (cfg, mut state, mut cmds, left, mut t) = rig_at(pose_a);
    let expected_a = math::hmd_front_pose(pose_a, SETTINGS_SPAWN_DISTANCE_METERS);

    let open_a = tap_toggle_settings(&mut state, &cfg, pose_a, left, &mut t, &mut cmds);
    assert!(state.settings.visible);
    assert!(affine_close(state.settings.pose, expected_a));
    assert!(emitted_transform(&open_a, expected_a));

    let close_a = tap_toggle_settings(&mut state, &cfg, pose_a, left, &mut t, &mut cmds);
    assert!(!state.settings.visible);
    assert!(close_a.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
    // Multi-tick HMD move and yaw while closed: the next open must respawn at B.
    for _ in 0..3 {
        tick_at(&mut state, &cfg, &mut cmds, pose_b, left, &mut t);
    }
    assert!(state.wrist.visible, "wrist must stay visible at pose B");
    let open_b = tap_toggle_settings(&mut state, &cfg, pose_b, left, &mut t, &mut cmds);
    let expected_b = math::hmd_front_pose(pose_b, SETTINGS_SPAWN_DISTANCE_METERS);
    assert!(state.settings.visible);
    assert!(affine_close(state.settings.pose, expected_b));
    assert!(
        (Vec3::from(expected_b.translation) - Vec3::from(expected_a.translation)).length() > 0.05,
        "test poses must yield distinct spawn transforms"
    );
    assert!(emitted_transform(&open_b, expected_b));
    assert!(!emitted_transform(&open_b, expected_a));
}

#[test]
fn user_resized_width_survives_reopen_at_new_hmd_pose() {
    let pose_a = hmd_pose(-10.0, Vec3::new(0.03, 0.05, 0.02));
    let pose_b = hmd_pose(28.0, Vec3::new(0.10, 0.07, 0.05));
    let (cfg, mut state, mut cmds, left, mut t) = rig_at(pose_a);
    let open_a = tap_toggle_settings(&mut state, &cfg, pose_a, left, &mut t, &mut cmds);
    assert!(state.settings.visible);
    assert!((state.settings.width_meters - SETTINGS_DEFAULT_WIDTH_METERS).abs() < 1e-6);
    assert!(emitted_width(&open_a, SETTINGS_DEFAULT_WIDTH_METERS));
    state.settings.width_meters = 1.25;
    let close_a = tap_toggle_settings(&mut state, &cfg, pose_a, left, &mut t, &mut cmds);
    assert!(!state.settings.visible);
    assert!(close_a.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
    tick_at(&mut state, &cfg, &mut cmds, pose_b, left, &mut t);
    tick_at(&mut state, &cfg, &mut cmds, pose_b, left, &mut t);
    assert!(state.wrist.visible, "wrist must stay visible at pose B");
    let open_b = tap_toggle_settings(&mut state, &cfg, pose_b, left, &mut t, &mut cmds);
    let expected_b = math::hmd_front_pose(pose_b, SETTINGS_SPAWN_DISTANCE_METERS);
    assert!(state.settings.visible);
    assert!((state.settings.width_meters - 1.25).abs() < 1e-6);
    assert!(affine_close(state.settings.pose, expected_b));
    assert!(emitted_width(&open_b, 1.25));
    assert!(emitted_transform(&open_b, expected_b));
}

#[test]
fn toggle_while_open_closes_and_next_toggle_spawns_at_current_hmd_pose() {
    let pose_a = hmd_pose(5.0, Vec3::new(0.01, 0.04, 0.02));
    let pose_b = hmd_pose(18.0, Vec3::new(-0.05, 0.06, 0.04));
    let pose_c = hmd_pose(-35.0, Vec3::new(0.09, 0.08, 0.07));
    let (cfg, mut state, mut cmds, left, mut t) = rig_at(pose_a);
    let expected_a = math::hmd_front_pose(pose_a, SETTINGS_SPAWN_DISTANCE_METERS);
    let open_a = tap_toggle_settings(&mut state, &cfg, pose_a, left, &mut t, &mut cmds);
    assert!(state.settings.visible);
    assert!(emitted_transform(&open_a, expected_a));
    // Moving the HMD while open does not block the close toggle.
    tick_at(&mut state, &cfg, &mut cmds, pose_b, left, &mut t);
    assert!(state.wrist.visible, "wrist must stay visible at pose B");
    let close = tap_toggle_settings(&mut state, &cfg, pose_b, left, &mut t, &mut cmds);
    assert!(!state.settings.visible);
    assert!(close.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Settings,
        visible: false,
    }));
    tick_at(&mut state, &cfg, &mut cmds, pose_c, left, &mut t);
    tick_at(&mut state, &cfg, &mut cmds, pose_c, left, &mut t);
    assert!(state.wrist.visible, "wrist must stay visible at pose C");
    let open_c = tap_toggle_settings(&mut state, &cfg, pose_c, left, &mut t, &mut cmds);
    let expected_c = math::hmd_front_pose(pose_c, SETTINGS_SPAWN_DISTANCE_METERS);
    assert!(state.settings.visible);
    assert!(affine_close(state.settings.pose, expected_c));
    assert!(emitted_transform(&open_c, expected_c));
    assert!(!emitted_transform(&open_c, expected_a));
}
