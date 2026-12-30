use crate::common;

use common::{frame, ray_aimed_at_desktop, single_monitor};
use domain::{AppConfig, AppState, ControllerSample, Hand, InteractionMode, new_command_buffer};
use glam::Vec2;

fn cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    cfg
}

fn assert_scopes(state: &AppState, high: Option<Hand>, scroll: Option<Hand>, depth: Option<Hand>) {
    assert_eq!(state.high_priority_hand(), high, "mode={:?}", state.mode);
    assert_eq!(state.scroll_action_hand(), scroll, "mode={:?}", state.mode);
    assert_eq!(state.grab_depth_hand(), depth, "mode={:?}", state.mode);
}

#[test]
fn hidden_idle_and_locked_desktop_expose_no_hand_scopes() {
    let cfg = cfg();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();

    // Fresh state without desktop windows stays Hidden across multiple ticks.
    for i in 0..3_u64 {
        state.tick(&frame(i * 11, ControllerSample::default()), &cfg, &mut cmds);
        assert_eq!(state.mode, InteractionMode::Hidden);
        assert_scopes(&state, None, None, None);
    }

    // Empty desktop handled as Idle once a visible window exists.
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(100, ControllerSample::default()), &cfg, &mut cmds);
    assert_eq!(state.mode, InteractionMode::Idle);
    assert_scopes(&state, None, None, None);

    // Locked window suppresses hover and all hand scopes over many ticks.
    state.window_mut(0).unwrap().locked = true;
    let ray = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    for i in 0..5_u64 {
        state.tick(&frame(200 + i * 11, ray), &cfg, &mut cmds);
        assert_eq!(state.mode, InteractionMode::Idle);
        assert_scopes(&state, None, None, None);
    }
}

#[test]
fn hover_click_grab_and_release_separate_scroll_and_depth_hands() {
    let cfg = cfg();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    let ray = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));

    // Desktop hover exposes scroll on the hovering hand, never depth.
    for i in 0..3_u64 {
        state.tick(&frame(100 + i * 11, ray), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::Hovering {
                hand: Hand::Right,
                ..
            }
        ));
        assert_scopes(&state, Some(Hand::Right), Some(Hand::Right), None);
    }

    // Trigger press enters ClickingOrDragging and suspends scrolling.
    let mut clicking = ray;
    clicking.trigger_value = 0.9;
    for i in 0..2_u64 {
        state.tick(&frame(200 + i * 11, clicking), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::ClickingOrDragging {
                hand: Hand::Right,
                ..
            }
        ));
        assert_scopes(&state, Some(Hand::Right), None, None);
    }

    // Releasing the click transitions through Idle for one tick before desktop hover;
    // Right stays high-priority while its ray still hits the desktop overlay.
    let mut released = ray;
    released.trigger_value = 0.0;
    state.tick(&frame(300, released), &cfg, &mut cmds);
    assert!(
        matches!(state.mode, InteractionMode::Idle),
        "release tick must settle to Idle, got {:?}",
        state.mode
    );
    assert_scopes(&state, Some(Hand::Right), None, None);
    state.tick(&frame(311, released), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::Hovering {
            hand: Hand::Right,
            ..
        }
    ));
    assert_scopes(&state, Some(Hand::Right), Some(Hand::Right), None);

    // Grabbing desktop moves the hand from scroll to depth and suspends scroll.
    let mut grabbing = ray;
    grabbing.grab_pressed = true;
    for i in 0..3_u64 {
        state.tick(&frame(400 + i * 11, grabbing), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::Grabbing {
                hand: Hand::Right,
                ..
            }
        ));
        assert_scopes(&state, Some(Hand::Right), None, Some(Hand::Right));
    }

    // Releasing the grab and hovering the desktop restores scroll and clears depth.
    let mut ungrab = ray;
    ungrab.grab_pressed = false;
    state.tick(&frame(500, ungrab), &cfg, &mut cmds);
    let mut returned_to_hover = false;
    for i in 0..3_u64 {
        state.tick(&frame(511 + i * 11, ray), &cfg, &mut cmds);
        if matches!(
            state.mode,
            InteractionMode::Hovering {
                hand: Hand::Right,
                ..
            }
        ) {
            returned_to_hover = true;
            assert_scopes(&state, Some(Hand::Right), Some(Hand::Right), None);
        }
    }
    assert!(
        returned_to_hover,
        "grab release must return to desktop hover"
    );
}
