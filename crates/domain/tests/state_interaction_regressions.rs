mod common;

use common::{
    aim_at_keyboard_key, dual_monitors, frame, ray_aimed_at_desktop as aim,
    ray_missing_all as miss, single_monitor, tap_wrist_button as tap, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::AppCommand::{self, AttachWindowMonitor, MouseButton, MoveMouseAbs};
use domain::InteractionMode::{ClickingOrDragging, Grabbing, Hidden, WristInteracting};
use domain::KeyboardLayoutKind::Jis;
use domain::MouseBtn::{self, Left};
use domain::OverlayId::{self, Desktop, Keyboard};
use domain::WristButtonAction::{CycleKeyboardSize, ToggleQuickSettings, ToggleWristHand};
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, DEFAULT_OVERLAY_DISTANCE, Hand,
    MonitorLayout, WristView, math, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

fn setup(layout: MonitorLayout) -> (AppConfig, AppState, CommandBuffer) {
    let mut cfg = AppConfig::default();
    (cfg.wrist.enabled, cfg.input.pointer_smoothing) = (false, 0.0);
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    (cfg, state, cmds)
}

fn btn(button: MouseBtn, pressed: bool) -> AppCommand {
    MouseButton { button, pressed }
}

fn trig(mut c: ControllerSample, v: f32) -> ControllerSample {
    c.trigger_value = v;
    c
}

fn mv(c: &[AppCommand]) -> Option<(i32, i32)> {
    c.iter().find_map(|x| match *x {
        MoveMouseAbs { x, y } => Some((x, y)),
        _ => None,
    })
}

fn click_state(s: &AppState) -> Option<(OverlayId, bool)> {
    match s.mode {
        ClickingOrDragging {
            target,
            is_dragging,
            ..
        } => Some((target, is_dragging)),
        _ => None,
    }
}

#[test]
fn click_snap_drag_and_history_regressions() {
    let (cfg, mut state, mut cmds) = setup(single_monitor());
    let mut right = trig(aim(&state, Vec2::new(0.5003, 0.5003)), 0.9);
    state.tick(&frame(50, right), &cfg, &mut cmds);
    let first_abs = mv(&cmds).expect("first click move");
    state.tick(&frame(61, right), &cfg, &mut cmds);
    right.trigger_value = 0.0;
    state.tick(&frame(72, right), &cfg, &mut cmds);
    let offset = Vec2::new(0.5003 + 8.0 / 1919.0, 0.5003);
    let mut hover = aim(&state, offset);
    state.tick(&frame(90, hover), &cfg, &mut cmds);
    assert_ne!(mv(&cmds).expect("hover move"), first_abs);
    hover.trigger_value = 0.9;
    state.tick(&frame(100, hover), &cfg, &mut cmds);
    assert!(cmds.contains(&btn(Left, true)) && mv(&cmds) == Some(first_abs));
    assert_eq!(click_state(&state), Some((Desktop(0), false)));
    state.tick(&frame(111, hover), &cfg, &mut cmds);
    assert!(mv(&cmds).is_none() && click_state(&state) == Some((Desktop(0), false)));
    hover.trigger_value = 0.0;
    state.tick(&frame(122, hover), &cfg, &mut cmds);
    assert!(cmds.contains(&btn(Left, false)) && click_state(&state).is_none());
    let (_, mut state, mut cmds) = setup(single_monitor());
    let mut drag = trig(aim(&state, Vec2::new(0.3, 0.3)), 0.9);
    state.tick(&frame(50, drag), &cfg, &mut cmds);
    drag = trig(aim(&state, Vec2::new(0.3 + 24.0 / 1919.0, 0.3)), 0.9);
    state.tick(&frame(61, drag), &cfg, &mut cmds);
    assert!(click_state(&state) == Some((Desktop(0), true)) && mv(&cmds).is_some());
    let (_, mut state, mut cmds) = setup(single_monitor());
    let mut c = trig(aim(&state, Vec2::new(0.5, 0.5)), 0.9);
    state.tick(&frame(500, c), &cfg, &mut cmds);
    let first_abs = mv(&cmds).expect("click1 move");
    c.trigger_value = 0.0;
    state.tick(&frame(510, c), &cfg, &mut cmds);
    assert_eq!(state.pointer.last_left_click_ms, Some(510));
    let uv = Vec2::new(0.5 + 8.0 / 1919.0, 0.5);
    let raw = single_monitor().uv_to_sendinput_abs(0, uv).expect("abs");
    let back = trig(aim(&state, uv), 0.9);
    state.tick(&frame(400, back), &cfg, &mut cmds);
    assert!(mv(&cmds) == Some(raw) && raw != first_abs && cmds.contains(&btn(Left, true)));
    let (_, mut state, mut cmds) = setup(single_monitor());
    let mut c = trig(aim(&state, Vec2::new(0.5, 0.5)), 0.9);
    state.tick(&frame(100, c), &cfg, &mut cmds);
    c.toggle_overlay = true;
    state.tick(&frame(111, c), &cfg, &mut cmds);
    assert!(!state.desktop_visible && matches!(state.mode, Hidden));
    assert!(cmds.contains(&btn(Left, false)));
    assert_eq!(state.pointer.last_left_click_ms, None);
    assert_eq!(state.pointer.last_left_click_px, None);
    let (_, mut state, mut cmds) = setup(dual_monitors());
    let mut c = trig(aim(&state, Vec2::new(0.5, 0.5)), 0.9);
    state.tick(&frame(50, c), &cfg, &mut cmds);
    c.trigger_value = 0.0;
    state.tick(&frame(61, c), &cfg, &mut cmds);
    assert_eq!(state.pointer.last_left_click_ms, Some(61));
    let switch = ControllerSample {
        valid: true,
        switch_monitor: true,
        ..Default::default()
    };
    state.tick(&frame(72, switch), &cfg, &mut cmds);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, AttachWindowMonitor { monitor_idx: 1, .. }))
    );
    assert_eq!(state.pointer.last_left_click_ms, None);
    assert_eq!(state.pointer.last_left_click_px, None);
}

#[test]
fn global_actions_cancel_active_grab_and_desktop_click() {
    let (cfg, mut state, mut cmds) = setup(single_monitor());
    let expected = math::hmd_front_pose(Affine3A::IDENTITY, DEFAULT_OVERLAY_DISTANCE);
    let mut grab = ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.2, 0.0, 0.3)),
        grab_pressed: true,
        stick: Vec2::new(0.0, 0.8),
        ..Default::default()
    };
    state.tick(&frame(10, grab), &cfg, &mut cmds);
    assert!(matches!(state.mode, Grabbing { .. }));
    grab.pose = Affine3A::from_translation(Vec3::new(0.5, 0.2, 0.1));
    state.tick(&frame(21, grab), &cfg, &mut cmds);
    assert_ne!(state.window(0).unwrap().pose, expected);
    grab.reset_overlay_pose = true;
    state.tick(&frame(32, grab), &cfg, &mut cmds);
    assert!(!matches!(state.mode, Grabbing { .. }) && state.window(0).unwrap().pose == expected);
    for reset in [false, true] {
        let (_, mut state, mut cmds) = setup(dual_monitors());
        let mut click = trig(aim(&state, Vec2::new(0.5, 0.5)), 0.9);
        state.tick(&frame(50, click), &cfg, &mut cmds);
        click.reset_overlay_pose = reset;
        click.switch_monitor = !reset;
        state.tick(&frame(61, click), &cfg, &mut cmds);
        assert!(cmds.contains(&btn(Left, false)) && click_state(&state).is_none());
    }
}

#[test]
fn wrist_actions_and_grab_override_safety_regressions() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, miss()), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    let settings = ToggleQuickSettings;
    tap(&mut state, &cfg, left, settings, &mut t, &mut cmds);
    assert!(state.wrist.view == WristView::QuickSettings && state.wrist.pressed_btn.is_none());
    assert_eq!(state.wrist.hovered_btn, Some(CycleKeyboardSize));
    tap(&mut state, &cfg, left, ToggleWristHand, &mut t, &mut cmds);
    assert_eq!(state.config.wrist.hand, Hand::Right);
    assert!(!matches!(state.mode, WristInteracting { .. }));
    assert!(state.wrist.hovered_btn.is_none() && state.wrist.pressed_btn.is_none());

    let (cfg, mut state, mut cmds) = setup(single_monitor());
    let mut c = trig(aim(&state, Vec2::new(0.5, 0.5)), 0.9);
    state.tick(&frame(50, c), &cfg, &mut cmds);
    assert_eq!(click_state(&state), Some((Desktop(0), false)));
    c.grab_pressed = true;
    state.tick(&frame(61, c), &cfg, &mut cmds);
    assert!(cmds.contains(&btn(Left, false)) && state.pointer.last_left_click_ms.is_none());
    assert_eq!(state.pointer.last_left_click_px, None);
    let (_, mut state, mut cmds) = setup(single_monitor());
    let mut toggle = miss();
    toggle.toggle_keyboard = true;
    state.tick(&frame(10, toggle), &cfg, &mut cmds);
    state.tick(&frame(20, ControllerSample::default()), &cfg, &mut cmds);
    let mut key = trig(aim_at_keyboard_key(&state, Jis, "a"), 0.9);
    state.tick(&frame(30, key), &cfg, &mut cmds);
    assert_eq!(click_state(&state), Some((Keyboard, false)));
    (key.toggle_keyboard, key.grab_pressed) = (true, true);
    state.tick(&frame(41, key), &cfg, &mut cmds);
    assert!(!state.keyboard_visible && state.keyboard.hovered_key.is_none());
    if let Grabbing { target, .. } = state.mode {
        assert_ne!(target, Keyboard);
    }
}
