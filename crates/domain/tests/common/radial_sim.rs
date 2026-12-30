#![allow(dead_code)]

use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DESKTOP_BAR_TEX_WIDTH,
    DESKTOP_BAR_WIDTH_METERS, HapticKind, InteractionMode, MonitorLayout, MonitorRect,
};
use glam::{Affine3A, Vec2, Vec3};

use super::bar_sim::{bar_sample, monitor_switch_button_uv};
use super::frame;

pub fn three_monitors() -> MonitorLayout {
    let r = |left, width, height, is_primary| MonitorRect {
        left,
        top: 0,
        width,
        height,
        is_primary,
    };
    MonitorLayout::from_monitors(&[
        r(0, 1920, 1080, true),
        r(1920, 2560, 1440, false),
        r(4480, 1920, 1080, false),
    ])
}

pub fn aim_plane_px(plane: Affine3A, offset_px: Vec2, trigger: f32) -> ControllerSample {
    let px_to_m = DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_TEX_WIDTH as f32;
    let local = Vec3::new(offset_px.x * px_to_m, -offset_px.y * px_to_m, 1.0);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_mat3_translation(plane.matrix3.into(), plane.transform_point3(local)),
        trigger_value: trigger,
        ..Default::default()
    }
}

pub fn has_haptic(cmds: &[AppCommand], kind: HapticKind) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::TriggerHaptic { kind: k, .. } if *k == kind))
}

pub fn has_attach(cmds: &[AppCommand], monitor_idx: usize) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::AttachWindowMonitor {
                window_id: 0,
                monitor_idx: m,
                ..
            } if *m == monitor_idx
        )
    })
}

pub fn open_radial(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t: &mut u64,
) -> (Affine3A, Affine3A, Vec<AppCommand>) {
    let base_pose = state.window(0).unwrap().bar_pose;
    let mon_uv = monitor_switch_button_uv();
    *t += 11;
    state.tick(&frame(*t, bar_sample(state, 0, mon_uv, 0.0)), cfg, cmds);
    let press_start = *t + 11;
    let mut open_cmds = Vec::new();
    for _ in 0..100 {
        *t += 11;
        state.tick(&frame(*t, bar_sample(state, 0, mon_uv, 0.9)), cfg, cmds);
        if let InteractionMode::MonitorRadial {
            radial_open,
            radial_pose,
            ..
        } = state.mode
        {
            if *t - press_start < cfg.input.radial_hold_ms {
                assert!(!radial_open, "opened too early at t={}", *t - press_start);
            }
            if radial_open {
                open_cmds.extend_from_slice(cmds);
                return (base_pose, radial_pose, open_cmds);
            }
        }
    }
    panic!("radial menu did not open within expected hold duration");
}
