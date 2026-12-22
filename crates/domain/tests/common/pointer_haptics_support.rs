#![allow(dead_code)]

use domain::{
    AppCommand, AppConfig, AppState, ConfigError, ControllerSample, Hand, HapticKind,
    KeyboardLayoutKind, new_command_buffer,
};
use glam::Vec3;

use super::{aim_at_keyboard_key, frame, single_monitor};

pub fn config_with(mutate: impl FnOnce(&mut domain::InputConfig)) -> Result<(), ConfigError> {
    let mut cfg = AppConfig::default();
    mutate(&mut cfg.input);
    cfg.validate()
}

pub fn dir_yaw(angle: f32) -> Vec3 {
    Vec3::new(angle.sin(), 0.0, -angle.cos())
}

pub fn yaw_of(dir: Vec3) -> f32 {
    dir.x.atan2(-dir.z)
}

pub fn stddev(values: &[f32]) -> f32 {
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt()
}

pub fn assert_close(actual: Vec3, expected: Vec3, what: &str) {
    assert!(
        (actual - expected).length() <= 1e-5,
        "{what}: actual={actual:?} expected={expected:?}"
    );
}

pub fn base_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.haptics_enabled = true;
    cfg.input.haptics_intensity = 0.60;
    cfg
}

pub fn open_keyboard(state: &mut AppState, cfg: &AppConfig, cmds: &mut domain::CommandBuffer) {
    let mut toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(0, toggle), cfg, cmds);
    assert!(state.keyboard_visible);
    toggle.toggle_keyboard = false;
    state.tick(&frame(10, toggle), cfg, cmds);
}

pub fn aim_key(state: &AppState) -> ControllerSample {
    aim_at_keyboard_key(state, KeyboardLayoutKind::Jis, "a")
}

pub fn has_haptic(cmds: &[AppCommand], kind: HapticKind) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::TriggerHaptic {
                hand: Hand::Right,
                kind: k,
                ..
            } if *k == kind
        )
    })
}

pub fn any_haptic(cmds: &[AppCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::TriggerHaptic { .. }))
}

pub fn new_state_cmds(cfg: AppConfig) -> (AppState, domain::CommandBuffer) {
    (AppState::new(cfg, single_monitor()), new_command_buffer())
}
