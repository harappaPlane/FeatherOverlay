use crate::common;

use common::{
    aim_at_keyboard_key, aim_at_wrist_uv, frame, ray_aimed_at_desktop as aim,
    ray_missing_all as miss, single_monitor, tap_wrist_button as tap, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::AppCommand::{self, MouseButton};
use domain::InteractionMode::{ClickingOrDragging, Grabbing, WristInteracting};
use domain::KeyboardLayoutKind::Jis;
use domain::MouseBtn::Left;
use domain::OverlayId::{Desktop, Keyboard};
use domain::WristButtonAction::{CycleKeyboardSize, ToggleQuickSettings, ToggleWristHand};
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, Hand, MonitorLayout,
    QUICK_SETTINGS_BUTTONS, WristView, new_command_buffer, wrist::wrist_world_transform,
};
use glam::Vec2;

fn setup(layout: MonitorLayout) -> (AppConfig, AppState, CommandBuffer) {
    let mut cfg = AppConfig::default();
    (cfg.wrist.enabled, cfg.input.pointer_smoothing) = (false, 0.0);
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    (cfg, state, cmds)
}

fn btn(button: domain::MouseBtn, pressed: bool) -> AppCommand {
    MouseButton { button, pressed }
}

fn trig(mut c: ControllerSample, v: f32) -> ControllerSample {
    c.trigger_value = v;
    c
}

fn click_state(s: &AppState) -> Option<(domain::OverlayId, bool)> {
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
    let size_btn = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|b| b.action == CycleKeyboardSize)
        .expect("cycle keyboard size button");
    let center = Vec2::new(
        (size_btn.u_min + size_btn.u_max) * 0.5,
        (size_btn.v_min + size_btn.v_max) * 0.5,
    );
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    t += 20;
    let hover = aim_at_wrist_uv(wrist_world, &cfg, center);
    state.tick(&wrist_frame(t, left, hover), &cfg, &mut cmds);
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
    assert!(cmds.contains(&domain::AppCommand::KeyScanCode {
        scancode: 0x1E,
        extended: false,
        pressed: true,
    }));
    assert!(state.keyboard.pressed_keys[1].is_some());
    (key.toggle_keyboard, key.grab_pressed) = (true, true);
    state.tick(&frame(41, key), &cfg, &mut cmds);
    assert!(
        !state.keyboard_visible
            && state.keyboard.hovered_keys[0].is_none()
            && state.keyboard.hovered_keys[1].is_none()
            && state.keyboard.pressed_keys[0].is_none()
            && state.keyboard.pressed_keys[1].is_none()
    );
    if let Grabbing { target, .. } = state.mode {
        assert_ne!(target, Keyboard);
    }
}
