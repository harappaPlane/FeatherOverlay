use crate::common::{aim_at_keyboard_key, frame, single_monitor, wrist_frame};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, Hand, HapticKind, KeyDef,
    KeyKind, KeyboardLayout, KeyboardLayoutKind, KeyboardSize, new_command_buffer,
};

pub const SC_A: u16 = 0x1E;
pub const SC_S: u16 = 0x1F;
pub const SC_SHIFT: u16 = 0x2A;
pub const DEFAULT_DELAY_MS: u64 = 400;
pub const DEFAULT_INTERVAL_MS: u64 = 50;

pub fn base_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    cfg.input.haptics_enabled = true;
    cfg.input.haptics_intensity = 0.6;
    cfg.keyboard.haptics_intensity = 0.6;
    cfg.keyboard.layout = KeyboardLayoutKind::Jis;
    cfg.keyboard.size = KeyboardSize::FullSize;
    cfg
}

pub fn setup() -> (AppConfig, AppState, CommandBuffer, u64) {
    setup_with(base_cfg())
}

pub fn setup_with(cfg: AppConfig) -> (AppConfig, AppState, CommandBuffer, u64) {
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    crate::common::ensure_window_zero(&mut state, &mut cmds);
    let mut show = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(10, show), &cfg, &mut cmds);
    assert!(state.keyboard_visible, "test setup must show the keyboard");
    show.toggle_keyboard = false;
    state.tick(&frame(20, show), &cfg, &mut cmds);
    (cfg, state, cmds, 20)
}

fn layout_for(cfg: &AppConfig) -> KeyboardLayout {
    KeyboardLayout::for_preset(cfg.keyboard.layout, cfg.keyboard.size)
}

pub fn key_by_kind(cfg: &AppConfig, kind: KeyKind) -> KeyDef {
    layout_for(cfg)
        .keys()
        .iter()
        .find(|k| k.kind == kind)
        .copied()
        .unwrap_or_else(|| panic!("missing keyboard key kind {kind:?}"))
}

pub fn key_by_label(cfg: &AppConfig, label: &str) -> KeyDef {
    layout_for(cfg)
        .keys()
        .iter()
        .find(|k| k.label == label)
        .copied()
        .unwrap_or_else(|| panic!("missing keyboard key label {label}"))
}

pub fn aim(state: &AppState, cfg: &AppConfig, label: &str, trigger: f32) -> ControllerSample {
    let mut sample = aim_at_keyboard_key(state, cfg.keyboard.layout, label);
    sample.trigger_value = trigger;
    sample
}

pub fn tick(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    now_ms: u64,
    right: ControllerSample,
) {
    state.tick(&frame(now_ms, right), cfg, cmds);
}

pub fn tick_hands(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    now_ms: u64,
    left: ControllerSample,
    right: ControllerSample,
) {
    state.tick(&wrist_frame(now_ms, left, right), cfg, cmds);
}

pub fn key_count(cmds: &[AppCommand], key: KeyDef, pressed: bool) -> usize {
    key_count_sc(cmds, key.scancode, key.extended, pressed)
}

pub fn key_count_sc(cmds: &[AppCommand], scancode: u16, extended: bool, pressed: bool) -> usize {
    cmds.iter()
        .filter(|c| {
            matches!(
                c,
                AppCommand::KeyScanCode {
                    scancode: sc,
                    extended: ext,
                    pressed: p,
                } if *sc == scancode && *ext == extended && *p == pressed
            )
        })
        .count()
}

pub fn any_key_press(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, AppCommand::KeyScanCode { pressed: true, .. }))
        .count()
}

pub fn haptic_count(cmds: &[AppCommand], hand: Hand, kind: HapticKind) -> usize {
    cmds.iter()
        .filter(|c| {
            matches!(
                c,
                AppCommand::TriggerHaptic {
                    hand: h,
                    kind: k,
                } if *h == hand && *k == kind
            )
        })
        .count()
}

pub fn repeat_haptic_count(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| {
            matches!(
                c,
                AppCommand::TriggerHaptic {
                    kind: HapticKind::KeyRepeat,
                    ..
                }
            )
        })
        .count()
}
