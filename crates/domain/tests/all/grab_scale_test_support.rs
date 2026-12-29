use crate::common::{
    ensure_window_zero, frame, ray_aimed_at_desktop, single_monitor, wrist_cfg_zero_offset,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, Hand, HapticKind,
    InteractionMode, MonitorLayout, OverlayId, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

pub const STEP_MS: u64 = 11;

pub fn base_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.input.grab_smoothing = 0.0;
    cfg.wrist.enabled = false;
    cfg
}

pub fn wrist_scale_cfg() -> AppConfig {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.input.pointer_smoothing = 0.0;
    cfg.input.grab_smoothing = 0.0;
    cfg
}

pub fn tick_right(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t: &mut u64,
    right: ControllerSample,
) {
    *t += STEP_MS;
    state.tick(&frame(*t, right), cfg, cmds);
}

pub fn setup_desktop(
    cfg: AppConfig,
    layout: MonitorLayout,
) -> (AppConfig, AppState, CommandBuffer, u64) {
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    (cfg, state, cmds, 0)
}

pub fn setup_desktop_single(cfg: AppConfig) -> (AppConfig, AppState, CommandBuffer, u64) {
    setup_desktop(cfg, single_monitor())
}

pub fn start_desktop_grab(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t: &mut u64,
) -> ControllerSample {
    let mut right = ray_aimed_at_desktop(state, Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    tick_right(state, cfg, cmds, t, right);
    assert!(
        matches!(
            state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Desktop(0),
                scale: None,
                ..
            }
        ),
        "mode={:?}",
        state.mode
    );
    right
}

pub fn enter_desktop_scale(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t: &mut u64,
    right: &mut ControllerSample,
) {
    right.trigger_value = 0.9;
    tick_right(state, cfg, cmds, t, *right);
    assert!(
        matches!(
            state.mode,
            InteractionMode::Grabbing {
                target: OverlayId::Desktop(0),
                scale: Some(_),
                ..
            }
        ),
        "mode={:?}",
        state.mode
    );
}

pub fn push_pose(right: &mut ControllerSample, base_pos: Vec3, axis: Vec3, delta_m: f32) {
    right.pose.translation = (base_pos + axis * delta_m).into();
}

pub fn haptic_count(cmds: &[AppCommand], hand: Hand, kind: HapticKind) -> usize {
    cmds.iter()
        .filter(|c| {
            matches!(
                c,
                AppCommand::TriggerHaptic {
                    hand: h,
                    kind: k
                } if *h == hand && *k == kind
            )
        })
        .count()
}

pub fn width_count(cmds: &[AppCommand], target: OverlayId) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, AppCommand::SetOverlayWidth { target: t, .. } if *t == target))
        .count()
}

pub fn has_width_tol(cmds: &[AppCommand], target: OverlayId, expected: f32, tol: f32) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::SetOverlayWidth {
                target: t,
                width_meters
            } if *t == target && (*width_meters - expected).abs() <= tol
        )
    })
}

pub fn has_width(cmds: &[AppCommand], target: OverlayId, expected: f32) -> bool {
    has_width_tol(cmds, target, expected, 1e-5)
}

pub fn save_count(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, AppCommand::SaveConfigAsync))
        .count()
}

pub fn all_widths_finite(cmds: &[AppCommand]) -> bool {
    cmds.iter().all(|c| match c {
        AppCommand::SetOverlayWidth { width_meters, .. } => width_meters.is_finite(),
        _ => true,
    })
}

pub fn affine_close(a: Affine3A, b: Affine3A, tol: f32) -> bool {
    a.to_cols_array()
        .iter()
        .zip(b.to_cols_array())
        .all(|(x, y)| (x - y).abs() <= tol)
}

pub fn approx(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}
