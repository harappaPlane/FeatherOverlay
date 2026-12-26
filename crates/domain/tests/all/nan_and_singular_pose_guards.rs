//! PR-A (P0-11) regression tests: NaN / infinity / singular-pose / inverted-clamp
//! guards across `domain` pointer, keyboard, wrist battery, grab, and math.

use crate::common;

use common::{
    aim_at_keyboard_key, frame, ray_aimed_at_desktop, single_monitor, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, DeviceBattery, Hand, InteractionMode,
    KeyboardLayoutKind, MouseBtn, OverlayId, math, new_command_buffer,
};
use glam::{Affine3A, Mat3, Vec2, Vec3};

fn pose_is_finite(p: Affine3A) -> bool {
    let m = p.matrix3;
    m.x_axis.is_finite()
        && m.y_axis.is_finite()
        && m.z_axis.is_finite()
        && p.translation.is_finite()
}

fn btn_cmd(pressed: bool) -> AppCommand {
    AppCommand::MouseButton {
        button: MouseBtn::Left,
        pressed,
    }
}

#[test]
fn nan_and_infinite_trigger_releases_active_desktop_click_and_recovers() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    for bad_trigger in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut right = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
        right.trigger_value = 0.9;
        state.tick(&frame(100, right), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::ClickingOrDragging { .. }
        ));
        assert!(cmds.contains(&btn_cmd(true)));
        state.tick(&frame(111, right), &cfg, &mut cmds);
        right.trigger_value = bad_trigger;
        state.tick(&frame(122, right), &cfg, &mut cmds);
        assert!(!matches!(
            state.mode,
            InteractionMode::ClickingOrDragging { .. }
        ));
        assert!(cmds.contains(&btn_cmd(false)));
        right.trigger_value = 0.0;
        state.tick(&frame(133, right), &cfg, &mut cmds);
        assert!(pose_is_finite(state.window(0).unwrap().pose));
    }
}

#[test]
fn nan_trigger_releases_active_keyboard_key_press() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(10, toggle), &cfg, &mut cmds);
    assert!(state.keyboard_visible);

    let mut right = aim_at_keyboard_key(&state, KeyboardLayoutKind::Us, "a");
    right.trigger_value = 0.9;
    state.tick(&frame(20, right), &cfg, &mut cmds);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, AppCommand::KeyScanCode { pressed: true, .. }))
    );
    right.trigger_value = f32::NAN;
    state.tick(&frame(31, right), &cfg, &mut cmds);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, AppCommand::KeyScanCode { pressed: false, .. }))
    );
}

#[test]
fn battery_nan_and_sub_percent_jitter_do_not_cause_infinite_wrist_redraws() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut input = wrist_frame(100, wrist_left_facing_hmd(), ControllerSample::default());
    input.batteries[0] = DeviceBattery {
        present: true,
        level: 0.75,
        is_charging: false,
    };
    state.tick(&input, &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    // Sub-1% jitter within the same second must NOT trigger RedrawWristUi.
    let mut jitter_redraws = 0usize;
    for (i, lvl) in [0.751_f32, 0.754, 0.746, 0.752, 0.749].iter().enumerate() {
        input.now_ms = 110 + (i as u64) * 11;
        input.batteries[0].level = *lvl;
        state.tick(&input, &cfg, &mut cmds);
        jitter_redraws += usize::from(cmds.contains(&AppCommand::RedrawWristUi));
    }
    assert_eq!(jitter_redraws, 0, "sub-1% jitter must not redraw wrist UI");

    // NaN battery across 10 ticks: at most 1 transition redraw (75% -> 0%), never 90Hz loop.
    let mut nan_redraws = 0usize;
    for i in 0..10_u64 {
        input.now_ms = 200 + i * 11;
        input.batteries[0].level = f32::NAN;
        state.tick(&input, &cfg, &mut cmds);
        nan_redraws += usize::from(cmds.contains(&AppCommand::RedrawWristUi));
    }
    assert!(nan_redraws <= 1, "NaN battery caused {nan_redraws} redraws");

    // Meaningful >=1% change and charging-state change MUST redraw.
    input.now_ms = 400;
    input.batteries[0].level = 0.80;
    state.tick(&input, &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    input.now_ms = 420;
    input.batteries[0].is_charging = true;
    state.tick(&input, &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
}

#[test]
fn hmd_front_pose_and_grab_resist_nan_singular_and_inverted_clamp_bounds() {
    let singular = Affine3A::from_mat3_translation(Mat3::ZERO, Vec3::ZERO);
    let nan_pose = Affine3A::from_translation(Vec3::NAN);
    let inf_pose = Affine3A::from_translation(Vec3::INFINITY);

    for bad_hmd in [singular, nan_pose, inf_pose] {
        for bad_dist in [1.5, f32::NAN, f32::INFINITY, -5.0] {
            assert!(pose_is_finite(math::hmd_front_pose(bad_hmd, bad_dist)));
        }
    }
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.grab_min_distance = 3.0;
    cfg.input.grab_max_distance = 1.0; // intentionally inverted
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    for (i, bad_pose) in [singular, nan_pose, inf_pose].iter().enumerate() {
        let mut inp = frame(
            10 + (i as u64) * 11,
            ControllerSample {
                valid: true,
                pose: *bad_pose,
                grab_pressed: true,
                stick: Vec2::new(f32::NAN, f32::INFINITY),
                ..Default::default()
            },
        );
        inp.dt_secs = f32::NAN;
        state.tick(&inp, &cfg, &mut cmds);
        assert!(
            pose_is_finite(state.window(0).unwrap().pose) && pose_is_finite(state.keyboard_pose)
        );
    }

    // Clean non-grab tick resets edge history, then aim at desktop center for a fresh rising edge.
    let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    state.tick(&frame(50, c), &cfg, &mut cmds);
    c.grab_pressed = true;
    c.stick = Vec2::new(0.0, 1.0);
    state.tick(&frame(100, c), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            hand: Hand::Right,
            target: OverlayId::Desktop(0),
            ..
        }
    ));

    c.pose = singular;
    c.stick = Vec2::NAN;
    let mut inp = frame(111, c);
    inp.dt_secs = f32::NAN;
    state.tick(&inp, &cfg, &mut cmds);
    assert!(pose_is_finite(state.window(0).unwrap().pose));
}
