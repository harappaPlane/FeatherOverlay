use domain::AppCommand::SetOverlayWidth;
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, InteractionMode, OverlayId, WallClockKey,
};
use glam::{Vec2, Vec3};

use super::ray_aimed_at_desktop;
use super::zero_alloc_grab_scale_kb_wrist::{run_keyboard_cycle, run_wrist_cycle};
use super::zero_alloc_sim::{Fired, tick_at};

pub(super) fn step(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    right: ControllerSample,
    now_ms: &mut u64,
) {
    let clock = WallClockKey::new(1, 1, 0, 0, 0);
    tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock, None);
}

fn run_desktop_cycle(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let prev_win = *state.window(0).expect("window 0");
    let mut right = ray_aimed_at_desktop(state, Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: None,
            ..
        }
    ));
    right.trigger_value = 0.9;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(0),
            scale: Some(_),
            ..
        }
    ));
    let start_pos = Vec3::from(right.pose.translation);
    let win_pos = state.window(0).expect("window 0").pose.translation;
    let axis = (Vec3::from(win_pos) - start_pos).normalize();
    right.pose.translation = (start_pos + axis * 0.1).into();
    step(state, cfg, cmds, wrist_left, right, now_ms);
    let old_width = prev_win.size.0;
    let new_width = state.window(0).expect("window 0").size.0;
    let scaled = cmds.iter().any(|c| {
        matches!(
            c,
            SetOverlayWidth {
                target: OverlayId::Desktop(0),
                ..
            }
        )
    }) && (new_width - old_width).abs() > 1e-5;
    assert!(scaled, "desktop grab scale must emit width and resize");
    if scaled {
        fired.grab_scale_desktop += 1;
    }
    right.trigger_value = 0.0;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    right.grab_pressed = false;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert_eq!(state.mode, InteractionMode::Idle);
    *state.window_mut(0).expect("window 0") = prev_win;
}

pub(super) fn run_grab_scale_scenarios(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    assert!(state.is_desktop_visible());
    assert_eq!(state.window_count(), 1);
    run_desktop_cycle(state, cfg, cmds, wrist_left, now_ms, fired);
    run_keyboard_cycle(state, cfg, cmds, wrist_left, now_ms, fired);
    run_wrist_cycle(state, cfg, cmds, wrist_left, now_ms, fired);
}
