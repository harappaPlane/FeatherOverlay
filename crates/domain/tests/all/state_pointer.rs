use crate::common;

use common::{frame, ray_aimed_at_desktop, single_monitor};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, Hand, InteractionMode,
    MAX_RAY_LENGTH, MouseBtn, new_command_buffer,
};
use glam::{Affine3A, Vec2};

#[test]
fn trigger_hysteresis_right_click_persistence_and_hover_dedup() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    // 0.799 stays Hovering and emits MoveMouseAbs; second identical tick deduplicates
    let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    c.trigger_value = 0.799;
    state.tick(&frame(10, c), &cfg, &mut cmds);
    assert!(matches!(state.mode, InteractionMode::Hovering { .. }));
    assert!(
        cmds.iter()
            .any(|x| matches!(x, AppCommand::MoveMouseAbs { .. }))
    );
    assert!(cmds.contains(&AppCommand::SetHighPriorityActionSet { active: true }));
    assert!(cmds.iter().any(|x| match x {
        AppCommand::UpdateLaser { visual: l, .. } => {
            l.visible && (l.v_max - 1.0 / MAX_RAY_LENGTH).abs() < 1e-5
        }
        _ => false,
    }));

    state.tick(&frame(20, c), &cfg, &mut cmds);
    assert!(
        !cmds
            .iter()
            .any(|x| matches!(x, AppCommand::MoveMouseAbs { .. }))
    );

    // Exact 0.80 with right_click_mod presses Right
    c.trigger_value = 0.80;
    c.right_click_mod = true;
    state.tick(&frame(30, c), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::ClickingOrDragging {
            button: MouseBtn::Right,
            ..
        }
    ));
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Right,
        pressed: true,
    }));

    // Releasing right_click_mod mid-drag at 0.601 keeps Right button pressed
    c = ray_aimed_at_desktop(&state, Vec2::new(0.6, 0.5));
    c.trigger_value = 0.601;
    c.right_click_mod = false;
    state.tick(&frame(40, c), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::ClickingOrDragging {
            button: MouseBtn::Right,
            is_dragging: true,
            ..
        }
    ));

    // Exact 0.60 releases Right button
    c.trigger_value = 0.60;
    state.tick(&frame(50, c), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Right,
        pressed: false,
    }));
}

#[test]
fn double_click_snap_scroll_deadzone_and_hand_switch() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    // Click 1 at exact pixel (960, 540)
    let mut c = ray_aimed_at_desktop(&state, Vec2::new(960.0 / 1919.0, 540.0 / 1079.0));
    c.trigger_value = 0.9;
    state.tick(&frame(50, c), &cfg, &mut cmds);
    let first_abs = cmds
        .iter()
        .find_map(|x| match *x {
            AppCommand::MoveMouseAbs { x, y } => Some((x, y)),
            _ => None,
        })
        .expect("first move");
    c.trigger_value = 0.0;
    state.tick(&frame(100, c), &cfg, &mut cmds);

    // Move 8px right (within 12px) and click within 300ms -> snaps back to first_abs
    let offset_8px = Vec2::new(968.0 / 1919.0, 540.0 / 1079.0);
    c = ray_aimed_at_desktop(&state, offset_8px);
    state.tick(&frame(200, c), &cfg, &mut cmds);
    let hover_abs = cmds
        .iter()
        .find_map(|x| match *x {
            AppCommand::MoveMouseAbs { x, y } => Some((x, y)),
            _ => None,
        })
        .expect("hover move");
    assert_ne!(hover_abs, first_abs);
    c.trigger_value = 0.9;
    state.tick(&frame(350, c), &cfg, &mut cmds);
    let snap_abs = cmds
        .iter()
        .find_map(|x| match *x {
            AppCommand::MoveMouseAbs { x, y } => Some((x, y)),
            _ => None,
        })
        .expect("snapped move");
    assert_eq!(snap_abs, first_abs);
    c.trigger_value = 0.0;
    state.tick(&frame(400, c), &cfg, &mut cmds);

    // Outside 300ms window -> no snap
    c = ray_aimed_at_desktop(&state, offset_8px);
    state.tick(&frame(701, c), &cfg, &mut cmds);
    c.trigger_value = 0.9;
    state.tick(&frame(710, c), &cfg, &mut cmds);
    assert!(
        !cmds
            .iter()
            .any(|x| matches!(x, AppCommand::MoveMouseAbs { .. }))
    );
    c.trigger_value = 0.0;
    state.tick(&frame(720, c), &cfg, &mut cmds);

    // Outside 12px radius from (968, 540) -> no snap
    c = ray_aimed_at_desktop(&state, Vec2::new(985.0 / 1919.0, 540.0 / 1079.0));
    c.trigger_value = 0.9;
    state.tick(&frame(800, c), &cfg, &mut cmds);
    let far_abs = cmds.iter().find_map(|x| match *x {
        AppCommand::MoveMouseAbs { x, y } => Some((x, y)),
        _ => None,
    });
    assert!(far_abs.is_some() && far_abs != Some(first_abs));
    c.trigger_value = 0.0;
    state.tick(&frame(820, c), &cfg, &mut cmds);

    // Desktop scroll requires right_click_mod; deadzone <= 0.15 emits nothing, > 0.15 emits 120
    c.right_click_mod = true;
    c.stick.y = 0.15;
    for i in 0..20 {
        state.tick(&frame(900 + i * 11, c), &cfg, &mut cmds);
        assert!(
            !cmds
                .iter()
                .any(|x| matches!(x, AppCommand::MouseWheel { .. }))
        );
    }
    c.stick.y = 1.0;
    let mut got_wheel = false;
    for i in 0..20 {
        state.tick(&frame(1200 + i * 11, c), &cfg, &mut cmds);
        if cmds.contains(&AppCommand::MouseWheel { delta: 120 }) {
            got_wheel = true;
            break;
        }
    }
    assert!(got_wheel);

    // Left hand steals active_hand when it hits and pulls trigger
    let mut left = ray_aimed_at_desktop(&state, Vec2::new(0.25, 0.5));
    left.trigger_value = 0.9;
    let input = FrameInput {
        now_ms: 1500,
        dt_secs: 0.011,
        hmd_pose: Affine3A::IDENTITY,
        left,
        right: c,
        ..Default::default()
    };
    state.tick(&input, &cfg, &mut cmds);
    assert_eq!(state.active_hand, Hand::Left);
}
