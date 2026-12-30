use crate::common;

use common::{aim_at_keyboard_key, frame, ray_missing_all, single_monitor};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, Hand, InteractionMode, KeyVisualState,
    KeyboardLayout, KeyboardLayoutKind, OverlayId, new_command_buffer,
};
use glam::{Affine3A, Vec3};

#[test]
fn keyboard_slide_off_key_redraws_normal() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let show_kb = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(0, show_kb), &cfg, &mut cmds);
    let layout = KeyboardLayout::for_kind(KeyboardLayoutKind::Jis);
    let a_id = layout.keys().iter().find(|k| k.label == "a").unwrap().id;
    let s_id = layout.keys().iter().find(|k| k.label == "s").unwrap().id;

    // Press 'a', then slide onto 's' while keeping trigger held -> 'a' redraws Normal
    let mut a = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    a.trigger_value = 0.9;
    state.tick(&frame(10, a), &cfg, &mut cmds);

    let mut s = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "s");
    s.trigger_value = 0.9;
    state.tick(&frame(20, s), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1E,
        extended: false,
        pressed: false,
    }));
    assert!(!cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1F,
        extended: false,
        pressed: true,
    }));
    assert!(cmds.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: a_id,
        state: KeyVisualState::Normal,
    }));
    assert!(cmds.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: s_id,
        state: KeyVisualState::Hovered,
    }));
    assert_eq!(
        state.keyboard.key_visual_state(a_id),
        KeyVisualState::Normal
    );

    // Release, press 's', then slide completely off keyboard -> 's' redraws Normal
    s.trigger_value = 0.0;
    state.tick(&frame(30, s), &cfg, &mut cmds);
    s.trigger_value = 0.9;
    state.tick(&frame(40, s), &cfg, &mut cmds);
    let mut away = ray_missing_all();
    away.trigger_value = 0.9;
    state.tick(&frame(50, away), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::KeyScanCode {
        scancode: 0x1F,
        extended: false,
        pressed: false,
    }));
    assert!(cmds.contains(&AppCommand::RedrawKeyboardKey {
        key_idx: s_id,
        state: KeyVisualState::Normal,
    }));
    assert_eq!(state.keyboard.hovered_keys, [None, None]);
    assert_eq!(
        state.keyboard.key_visual_state(s_id),
        KeyVisualState::Normal
    );
}

#[test]
fn hiding_keyboard_during_keyboard_grab_ends_grab() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let show_kb = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(0, show_kb), &cfg, &mut cmds);
    assert!(state.keyboard_visible);

    // Start grabbing OverlayId::Keyboard
    let mut grab = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    grab.grab_pressed = true;
    state.tick(&frame(10, grab), &cfg, &mut cmds);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            hand: Hand::Right,
            target: OverlayId::Keyboard,
            ..
        }
    ));

    // Hide keyboard while grab stays held and controller moves -> grab ends immediately
    let kb_pose_before_hide = state.keyboard_pose;
    grab.pose = Affine3A::from_translation(Vec3::new(0.4, 0.2, 0.0));
    grab.toggle_keyboard = true;
    state.tick(&frame(20, grab), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    assert_eq!(state.mode, InteractionMode::Idle);
    assert_eq!(state.keyboard_pose, kb_pose_before_hide);
    assert!(cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Keyboard,
        visible: false,
    }));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Keyboard,
            ..
        }
    )));
}
