mod common;
#[path = "common/wrist_grab_support.rs"]
mod wrist_grab_support;

use common::hand_switch_support::{clicked, clicking, hovering};
use common::{frame, ray_aimed_at_desktop, ray_missing_all, single_monitor, wrist_cfg_zero_offset};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, Hand, InteractionMode,
    OverlayId, new_command_buffer,
};
use glam::Vec2;
use wrist_grab_support::run_wrist_grab;

fn no_wrist_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    cfg
}

#[test]
fn idle_hover_grab_and_lock_scope_hands() {
    let cfg = no_wrist_cfg();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    assert_eq!(state.mode, InteractionMode::Idle);
    assert_eq!(state.high_priority_hand(), None);
    assert_eq!(state.scroll_action_hand(), None);
    assert_eq!(state.grab_depth_hand(), None);

    // Right hover on desktop enables scrolling directly (without right_click_mod)
    // and scopes both active and scroll action sets to Right.
    let mut hover = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    hover.stick = Vec2::new(0.0, 1.0);
    let mut saw_wheel = false;
    for i in 0..30_u64 {
        state.tick(&frame(100 + i * 11, hover), &cfg, &mut cmds);
        saw_wheel |= cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MouseWheel { .. }));
        assert_eq!(state.high_priority_hand(), Some(Hand::Right));
        assert_eq!(state.scroll_action_hand(), Some(Hand::Right));
        assert_eq!(state.grab_depth_hand(), None);
        if saw_wheel {
            break;
        }
    }
    assert!(saw_wheel, "desktop hover stick must emit MouseWheel");

    // Grabbing desktop with Left hand scopes high-priority and depth actions to
    // Left while scroll stays suspended until desktop hover resumes.
    let mut state = AppState::new(cfg, single_monitor());
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    let mut left = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    left.grab_pressed = true;
    let grab = FrameInput {
        now_ms: 100,
        dt_secs: 1.0 / 90.0,
        left,
        ..Default::default()
    };
    state.tick(&grab, &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            hand: Hand::Left,
            target: OverlayId::Desktop(0),
            ..
        }
    ));
    assert_eq!(state.high_priority_hand(), Some(Hand::Left));
    assert_eq!(state.scroll_action_hand(), None);
    assert_eq!(state.grab_depth_hand(), Some(Hand::Left));
    state.tick(
        &FrameInput {
            now_ms: 111,
            ..grab
        },
        &cfg,
        &mut cmds,
    );
    assert_eq!(state.high_priority_hand(), Some(Hand::Left));
    assert_eq!(state.scroll_action_hand(), None);
    assert_eq!(state.grab_depth_hand(), Some(Hand::Left));

    // Locked mode suppresses hover, high-priority, scroll, and OS input.
    let mut state = AppState::new(cfg, single_monitor());
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    state.window_mut(0).unwrap().locked = true;
    hover.right_click_mod = true;
    hover.stick = Vec2::new(0.0, 1.0);
    for i in 0..20_u64 {
        state.tick(&frame(200 + i * 11, hover), &cfg, &mut cmds);
        assert_eq!(state.mode, InteractionMode::Idle);
        assert_eq!(state.high_priority_hand(), None);
        assert_eq!(state.scroll_action_hand(), None);
        assert_eq!(state.grab_depth_hand(), None);
        assert!(!cmds.iter().any(|c| matches!(
            c,
            AppCommand::MouseWheel { .. } | AppCommand::MouseButton { .. }
        )));
    }
}

#[test]
fn hand_switch_requires_press_and_first_press_does_not_click() {
    let cfg = no_wrist_cfg();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    let right_hit = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    let left_hit = ray_aimed_at_desktop(&state, Vec2::new(0.35, 0.5));
    let input = |now_ms, left, right| FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        left,
        right,
        ..Default::default()
    };

    state.tick(
        &input(100, ControllerSample::default(), right_hit),
        &cfg,
        &mut cmds,
    );
    assert_eq!(state.active_hand, Hand::Right);
    assert!(hovering(&state, Hand::Right, OverlayId::Desktop(0)));
    // Hover-only opposite hand never switches, even after several seconds.
    for i in 0..300_u64 {
        state.tick(
            &input(200 + i * 11, left_hit, ray_missing_all()),
            &cfg,
            &mut cmds,
        );
        assert_eq!(state.active_hand, Hand::Right);
        assert_eq!(state.mode, InteractionMode::Idle);
        assert!(!clicked(&cmds));
    }
    // Trigger rising switches on that press without clicking.
    let mut left_trigger = ray_aimed_at_desktop(&state, Vec2::new(0.35, 0.5));
    left_trigger.trigger_value = 0.9;
    state.tick(
        &input(4000, left_trigger, ray_missing_all()),
        &cfg,
        &mut cmds,
    );
    assert_eq!(state.active_hand, Hand::Left);
    assert!(hovering(&state, Hand::Left, OverlayId::Desktop(0)));
    assert!(!clicked(&cmds));
    // Holding emits nothing; release and pull again clicks.
    state.tick(
        &input(4011, left_trigger, ray_missing_all()),
        &cfg,
        &mut cmds,
    );
    assert!(!clicked(&cmds));
    left_trigger.trigger_value = 0.0;
    state.tick(
        &input(4022, left_trigger, ray_missing_all()),
        &cfg,
        &mut cmds,
    );
    left_trigger.trigger_value = 0.9;
    state.tick(
        &input(4033, left_trigger, ray_missing_all()),
        &cfg,
        &mut cmds,
    );
    assert!(clicking(&state, Hand::Left, false));
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: domain::MouseBtn::Left,
        pressed: true,
    }));
}

#[test]
fn wrist_grab_updates_offsets_persists_and_stays_visible_angled_away() {
    run_wrist_grab(false, wrist_cfg_zero_offset());
}

#[test]
fn wrist_grab_works_while_desktop_is_hidden() {
    run_wrist_grab(true, wrist_cfg_zero_offset());
}
