use crate::common;

use common::{single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd};
use domain::state::keyboard::{KeyboardState, StickyState};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, DeviceRole, Hand, KeyDef, KeyKind,
    KeyVisualState, KeyboardLayout, KeyboardLayoutKind, ModKey, OverlayId, new_command_buffer,
};
use glam::Vec2;
fn cmd_pos(cmds: &[AppCommand], pred: impl Fn(&AppCommand) -> bool) -> usize {
    cmds.iter().position(pred).expect("missing command")
}
fn find_key(layout: KeyboardLayout, pred: impl Fn(&KeyDef) -> bool) -> KeyDef {
    *layout.keys().iter().find(|k| pred(k)).expect("missing key")
}
fn key_center(key: &KeyDef) -> Vec2 {
    Vec2::new((key.u_min + key.u_max) * 0.5, (key.v_min + key.v_max) * 0.5)
}
fn redraw_states(out: &[AppCommand], key_idx: u8) -> Vec<KeyVisualState> {
    out.iter()
        .filter_map(|c| match *c {
            AppCommand::RedrawKeyboardKey {
                key_idx: idx,
                state,
            } if idx == key_idx => Some(state),
            _ => None,
        })
        .collect()
}
#[test]
fn wrist_first_show_orders_setup_before_visible_and_single_monitor_cycle_noops() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(
        &wrist_frame(100, left, ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    assert!(state.wrist.visible);
    let transform = cmd_pos(&cmds, |c| {
        matches!(
            c,
            AppCommand::SetOverlayTransformTrackedDevice {
                target: OverlayId::Wrist,
                role: DeviceRole::LeftController,
                ..
            }
        )
    });
    let width = cmd_pos(&cmds, |c| {
        matches!(
            c,
            AppCommand::SetOverlayWidth {
                target: OverlayId::Wrist,
                ..
            }
        )
    });
    let redraw = cmd_pos(&cmds, |c| matches!(c, AppCommand::RedrawWristUi));
    let visible = cmd_pos(&cmds, |c| {
        matches!(
            c,
            AppCommand::SetOverlayVisible {
                target: OverlayId::Wrist,
                visible: true
            }
        )
    });
    assert!(
        transform < width && width < redraw && redraw < visible,
        "first-show order"
    );

    state.tick(
        &wrist_frame(111, left, ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    assert!(state.wrist.visible);
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: true
        }
    )));

    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(
        &wrist_frame(0, ControllerSample::default(), ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    let switch = ControllerSample {
        valid: true,
        switch_monitor: true,
        ..Default::default()
    };
    state.tick(
        &wrist_frame(10, ControllerSample::default(), switch),
        &cfg,
        &mut cmds,
    );
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
}

#[test]
fn keyboard_release_all_deduplicates_and_silent_release_has_no_redraw() {
    let kind = KeyboardLayoutKind::Us;
    let layout = KeyboardLayout::for_kind(kind);
    let a = find_key(layout, |k| k.label == "a" && k.kind == KeyKind::Normal);
    let shift = find_key(layout, |k| k.kind == KeyKind::Modifier(ModKey::Shift));
    let ctrl = find_key(layout, |k| k.kind == KeyKind::Modifier(ModKey::Ctrl));

    let mut kb = KeyboardState::default();
    let mut out = new_command_buffer();
    kb.update_hover_for_hand(Hand::Right, layout, Some(key_center(&a)), &mut out);
    kb.press_key_for_hand(Hand::Right, &a, kind, &mut out);
    out.clear();
    kb.release_all(kind, &mut out);
    assert_eq!(
        redraw_states(&out, a.id),
        [KeyVisualState::Normal],
        "key once"
    );
    assert_eq!(kb.key_visual_state(a.id), KeyVisualState::Normal);

    let mut kb = KeyboardState::default();
    let mut out = new_command_buffer();
    kb.update_hover_for_hand(Hand::Right, layout, Some(key_center(&shift)), &mut out);
    kb.press_key_for_hand(Hand::Right, &shift, kind, &mut out);
    out.clear();
    kb.release_all(kind, &mut out);
    assert_eq!(
        redraw_states(&out, shift.id),
        [KeyVisualState::Normal],
        "modifier once"
    );
    assert_eq!(kb.key_visual_state(shift.id), KeyVisualState::Normal);
    assert_eq!(kb.shift.state, StickyState::Off);
    let mut kb = KeyboardState::default();
    let mut out = new_command_buffer();
    kb.update_hover_for_hand(Hand::Right, layout, Some(key_center(&a)), &mut out);
    kb.press_key_for_hand(Hand::Right, &shift, kind, &mut out);
    kb.press_key_for_hand(Hand::Right, &shift, kind, &mut out);
    kb.press_key_for_hand(Hand::Right, &ctrl, kind, &mut out);
    kb.press_key_for_hand(Hand::Right, &a, kind, &mut out);
    out.clear();
    kb.release_all_silent(kind, &mut out);
    assert!(
        !out.iter()
            .any(|c| matches!(c, AppCommand::RedrawKeyboardKey { .. }))
    );
    for scancode in [a.scancode, shift.scancode, ctrl.scancode] {
        assert!(
            out.iter().any(|c| matches!(
                c,
                AppCommand::KeyScanCode {
                    scancode: sc,
                    pressed: false,
                    ..
                } if *sc == scancode
            )),
            "missing key-up for scancode {scancode:#x}"
        );
    }
    assert_eq!(kb.hovered_keys, [None, None]);
    assert_eq!(kb.pressed_keys, [None, None]);
    for slot in [kb.shift, kb.ctrl, kb.alt] {
        assert_eq!(slot.state, StickyState::Off);
        assert!(slot.active.is_none());
    }
}

#[test]
fn keyboard_modifier_visual_state_matches_sticky_state_not_pressed() {
    let kind = KeyboardLayoutKind::Us;
    let layout = KeyboardLayout::for_kind(kind);
    let shift = find_key(layout, |k| k.kind == KeyKind::Modifier(ModKey::Shift));
    let mut kb = KeyboardState::default();
    let mut out = new_command_buffer();
    kb.press_key_for_hand(Hand::Right, &shift, kind, &mut out);
    assert_eq!(kb.key_visual_state(shift.id), KeyVisualState::OneShot);
    kb.press_key_for_hand(Hand::Right, &shift, kind, &mut out);
    assert_eq!(kb.key_visual_state(shift.id), KeyVisualState::Locked);
    kb.press_key_for_hand(Hand::Right, &shift, kind, &mut out);
    assert_eq!(kb.key_visual_state(shift.id), KeyVisualState::Normal);
    assert_ne!(kb.key_visual_state(shift.id), KeyVisualState::Pressed);
}
