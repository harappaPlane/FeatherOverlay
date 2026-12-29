use domain::AppCommand::{AttachWindowMonitor, RedrawDesktopBar, TriggerHaptic};
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, DESKTOP_BAR_TEX_WIDTH,
    DESKTOP_BAR_WIDTH_METERS, HapticKind, InteractionMode, WallClockKey,
};
use glam::{Affine3A, Vec2, Vec3};

use super::bar_sim::{bar_sample, monitor_switch_button_uv};
use super::zero_alloc_sim::{Fired, tick_at};

fn aim_plane_offset_px(plane: Affine3A, offset_px: Vec2, trigger: f32) -> ControllerSample {
    let px_to_m = DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_TEX_WIDTH as f32;
    let local = Vec3::new(offset_px.x * px_to_m, -offset_px.y * px_to_m, 1.0);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_mat3_translation(plane.matrix3.into(), plane.transform_point3(local)),
        trigger_value: trigger,
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_radial_scenario(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    left: ControllerSample,
    now_ms: &mut u64,
    fired: &mut Fired,
    ticks: &mut usize,
) {
    let clock = WallClockKey::new(1, 1, 0, 0, 0);
    let mon_uv = monitor_switch_button_uv();
    let start_mon = state.window(0).expect("win 0").monitor_idx;
    let mut step = |state: &mut AppState, cmds: &mut CommandBuffer, right: ControllerSample| {
        tick_at(state, cfg, cmds, left, right, now_ms, clock, None);
        *ticks += 1;
    };

    // Hover and hold past default 280ms to open the radial menu.
    step(state, cmds, bar_sample(state, 0, mon_uv, 0.0));
    let mut opened_pose = None;
    for _ in 0..30 {
        step(state, cmds, bar_sample(state, 0, mon_uv, 0.9));
        if let InteractionMode::MonitorRadial {
            radial_open: true,
            radial_pose,
            ..
        } = state.mode
        {
            if opened_pose.is_none() {
                opened_pose = Some(radial_pose);
                if cmds.contains(&RedrawDesktopBar(0)) {
                    fired.radial_opened += 1;
                }
            }
            break;
        }
    }
    let radial_pose = opened_pose.expect("radial menu must open after hold");

    // Hover sector 0 (12 o'clock) then switch to sector 1 (6 o'clock for 2 monitors).
    let mut prev_sel = None;
    for offset in [Vec2::new(0.0, -100.0), Vec2::new(0.0, 100.0)] {
        step(state, cmds, aim_plane_offset_px(radial_pose, offset, 0.9));
        if let InteractionMode::MonitorRadial {
            selected: Some(sel),
            ..
        } = state.mode
            && prev_sel != Some(sel)
            && cmds.contains(&RedrawDesktopBar(0))
        {
            fired.radial_sector_changed += 1;
            prev_sel = Some(sel);
        }
    }
    assert!(fired.radial_sector_changed >= 2, "expected 2 sector hits");

    // Select the other monitor sector and release to confirm.
    let target_offset = if start_mon == 0 {
        Vec2::new(0.0, 100.0)
    } else {
        Vec2::new(0.0, -100.0)
    };
    step(
        state,
        cmds,
        aim_plane_offset_px(radial_pose, target_offset, 0.9),
    );
    step(
        state,
        cmds,
        aim_plane_offset_px(radial_pose, target_offset, 0.0),
    );
    let confirmed = cmds.iter().any(|c| {
        matches!(
            c,
            AttachWindowMonitor { window_id: 0, .. }
                | TriggerHaptic {
                    kind: HapticKind::ButtonConfirm,
                    ..
                }
        )
    });
    if confirmed && state.window(0).expect("win 0").monitor_idx != start_mon {
        fired.radial_confirmed += 1;
    }
}
