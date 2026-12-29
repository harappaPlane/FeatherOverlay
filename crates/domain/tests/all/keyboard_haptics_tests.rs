use crate::common;

use common::{aim_at_keyboard_key, frame, single_monitor};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, Hand, HapticKind, KeyboardLayoutKind,
    emit_keyboard_haptic, new_command_buffer,
};

fn setup_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.input.haptics_enabled = true;
    cfg.input.haptics_intensity = 0.60;
    cfg.keyboard.haptics_intensity = 0.60;
    cfg.keyboard.layout = KeyboardLayoutKind::Us;
    cfg
}

fn open_with_cfg(mut cfg: AppConfig) -> (AppConfig, AppState, domain::CommandBuffer, u64) {
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut t = 0_u64;
    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    t += 10;
    state.tick(&frame(t, toggle), &cfg, &mut cmds);
    t += 10;
    state.tick(&frame(t, ControllerSample::default()), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    (cfg, state, cmds, t)
}

fn has_haptic(cmds: &[AppCommand], hand: Hand, kind: HapticKind) -> bool {
    cmds.contains(&AppCommand::TriggerHaptic { hand, kind })
}

fn any_haptic(cmds: &[AppCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::TriggerHaptic { .. }))
}

#[test]
fn emit_keyboard_haptic_respects_enabled_and_keyboard_intensity() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();

    emit_keyboard_haptic(
        &state,
        Hand::Right,
        HapticKind::KeyboardHoverTick,
        &mut cmds,
    );
    emit_keyboard_haptic(&state, Hand::Left, HapticKind::KeyPress, &mut cmds);
    assert_eq!(cmds.len(), 2);
    assert!(has_haptic(
        &cmds,
        Hand::Right,
        HapticKind::KeyboardHoverTick
    ));
    assert!(has_haptic(&cmds, Hand::Left, HapticKind::KeyPress));

    cmds.clear();
    state.config.keyboard.haptics_intensity = 0.0;
    emit_keyboard_haptic(
        &state,
        Hand::Right,
        HapticKind::KeyboardHoverTick,
        &mut cmds,
    );
    emit_keyboard_haptic(&state, Hand::Right, HapticKind::KeyPress, &mut cmds);
    assert!(
        cmds.is_empty(),
        "keyboard haptics_intensity=0 must suppress all keyboard haptics"
    );

    state.config.keyboard.haptics_intensity = 1.0;
    state.config.input.haptics_enabled = false;
    emit_keyboard_haptic(
        &state,
        Hand::Right,
        HapticKind::KeyboardHoverTick,
        &mut cmds,
    );
    emit_keyboard_haptic(&state, Hand::Right, HapticKind::KeyPress, &mut cmds);
    assert!(
        cmds.is_empty(),
        "haptics_enabled=false must suppress keyboard haptics even at high keyboard intensity"
    );
}

#[test]
fn keyboard_hover_emits_keyboard_hover_tick_and_press_emits_key_press() {
    let (cfg, mut state, mut cmds, mut t) = open_with_cfg(setup_cfg());
    let mut on_a = aim_at_keyboard_key(&state, cfg.keyboard.layout, "a");

    t += 10;
    state.tick(&frame(t, on_a), &cfg, &mut cmds);
    assert!(state.keyboard.hovered_keys[1].is_some());
    assert!(state.high_priority_hands()[1]);
    assert!(has_haptic(
        &cmds,
        Hand::Right,
        HapticKind::KeyboardHoverTick
    ));
    assert!(
        !has_haptic(&cmds, Hand::Right, HapticKind::HoverTick),
        "keyboard hover must not emit generic HoverTick"
    );

    t += 10;
    state.tick(&frame(t, on_a), &cfg, &mut cmds);
    assert!(
        !any_haptic(&cmds),
        "holding hover on the same key must not retrigger KeyboardHoverTick"
    );

    on_a.trigger_value = 0.9;
    t += 10;
    state.tick(&frame(t, on_a), &cfg, &mut cmds);
    assert!(has_haptic(&cmds, Hand::Right, HapticKind::KeyPress));
}

#[test]
fn keyboard_haptics_suppressed_when_disabled_or_keyboard_intensity_zero() {
    for (enabled, kb_intensity) in [(false, 1.0_f32), (true, 0.0_f32)] {
        let mut cfg = setup_cfg();
        cfg.input.haptics_enabled = enabled;
        cfg.keyboard.haptics_intensity = kb_intensity;
        let (cfg, mut state, mut cmds, mut t) = open_with_cfg(cfg);

        let mut on_a = aim_at_keyboard_key(&state, cfg.keyboard.layout, "a");
        t += 10;
        state.tick(&frame(t, on_a), &cfg, &mut cmds);
        assert!(state.keyboard.hovered_keys[1].is_some());
        assert!(state.high_priority_hands()[1]);
        assert!(
            !any_haptic(&cmds),
            "hover haptic must be suppressed for enabled={enabled}, kb={kb_intensity}"
        );

        on_a.trigger_value = 0.9;
        t += 10;
        state.tick(&frame(t, on_a), &cfg, &mut cmds);
        assert!(
            cmds.iter().any(|c| matches!(
                c,
                AppCommand::KeyScanCode {
                    scancode: 0x1E,
                    pressed: true,
                    ..
                }
            )),
            "key press itself must still be emitted"
        );
        assert!(
            !any_haptic(&cmds),
            "KeyPress haptic must be suppressed for enabled={enabled}, kb={kb_intensity}"
        );
    }
}
