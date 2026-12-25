#![allow(dead_code)]

use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DesktopBarAction, Hand,
    InteractionMode, OverlayId, WristButtonAction, new_command_buffer,
};

use super::{
    frame, ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};

pub fn no_wrist_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    (cfg.wrist.enabled, cfg.input.pointer_smoothing) = (false, 0.0);
    cfg
}

pub fn setup(cfg: &AppConfig) -> (AppState, CommandBuffer) {
    let mut s = AppState::new(*cfg, single_monitor());
    let mut cmds = new_command_buffer();
    super::ensure_window_zero(&mut s, &mut cmds);
    s.tick(&frame(0, ControllerSample::default()), cfg, &mut cmds);
    (s, cmds)
}

pub fn wrist_setup() -> (AppConfig, AppState, CommandBuffer, ControllerSample) {
    let cfg = wrist_cfg_zero_offset();
    let mut s = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    super::ensure_window_zero(&mut s, &mut cmds);
    let left = wrist_left_facing_hmd();
    step(&mut s, &cfg, &mut cmds, 100, left, ray_missing_all());
    assert!(s.wrist.visible);
    (cfg, s, cmds, left)
}

pub fn step(
    s: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    now: u64,
    left: ControllerSample,
    right: ControllerSample,
) {
    s.tick(&wrist_frame(now, left, right), cfg, cmds);
}

pub fn step_r(
    s: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    now: u64,
    right: ControllerSample,
) {
    s.tick(&frame(now, right), cfg, cmds);
}

/// Mirrors production `sample_hand` dropping unread button values.
pub fn unread(mut c: ControllerSample) -> ControllerSample {
    c.actions_sampled = false;
    (c.trigger_value, c.grab_pressed) = (0.0, false);
    c
}

pub fn clicked(cmds: &[AppCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::MouseButton { pressed: true, .. }))
}

pub fn keyed(cmds: &[AppCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::KeyScanCode { pressed: true, .. }))
}

pub fn assert_holds(
    s: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t0: u64,
    left: ControllerSample,
    right: ControllerSample,
    n: u64,
) {
    let hand = s.active_hand;
    for i in 0..n {
        step(s, cfg, cmds, t0 + i * 11, left, right);
        assert_eq!(s.active_hand, hand);
    }
}

pub fn hovering(s: &AppState, hand: Hand, target: OverlayId) -> bool {
    matches!(
        s.mode,
        InteractionMode::Hovering {
            hand: h,
            target: t,
            ..
        } if h == hand && t == target
    )
}

pub fn clicking(s: &AppState, hand: Hand, dragging: bool) -> bool {
    matches!(
        s.mode,
        InteractionMode::ClickingOrDragging {
            hand: h,
            is_dragging: d,
            ..
        } if h == hand && d == dragging
    )
}

pub fn grabbing(s: &AppState, hand: Hand, target: OverlayId) -> bool {
    matches!(
        s.mode,
        InteractionMode::Grabbing {
            hand: h,
            target: t,
            ..
        } if h == hand && t == target
    )
}

pub fn bar_state(
    s: &AppState,
    hand: Hand,
    hovered: Option<DesktopBarAction>,
    pressed: Option<DesktopBarAction>,
    dragging: bool,
) -> bool {
    matches!(
        s.mode,
        InteractionMode::BarInteracting {
            hand: h,
            hovered: hv,
            pressed: pr,
            dragging_opacity: d,
            ..
        } if h == hand && hv == hovered && pr == pressed && d == dragging
    )
}

pub fn bar_dragging(s: &AppState, hand: Hand) -> bool {
    matches!(
        s.mode,
        InteractionMode::BarInteracting {
            hand: h,
            dragging_opacity: true,
            ..
        } if h == hand
    )
}

pub fn wrist_state(s: &AppState, hand: Hand, pressed: Option<WristButtonAction>) -> bool {
    matches!(
        s.mode,
        InteractionMode::WristInteracting {
            hand: h,
            pressed_btn: p,
            ..
        } if h == hand && p == pressed
    )
}
