use domain::wrist::{satellite_dimensions_px, satellite_width_meters};
use domain::{AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, OverlayId};
use glam::{Affine3A, Vec2, Vec3};

use super::{ray_missing_all, wrist_frame};

/// Extracts the most recent world-space transform for a satellite overlay.
#[must_use]
pub fn satellite_world_from_cmds(
    cmds: &[AppCommand],
    target: OverlayId,
    attached_pose: Affine3A,
) -> Option<Affine3A> {
    cmds.iter().rev().find_map(|c| match *c {
        AppCommand::SetOverlayTransform {
            target: t,
            transform,
        } if t == target => Some(transform),
        AppCommand::SetOverlayTransformTrackedDevice {
            target: t,
            transform,
            ..
        } if t == target => Some(attached_pose * transform),
        _ => None,
    })
}

/// Records the latest satellite world transform observed in a command buffer.
pub fn track_world(
    cmds: &[AppCommand],
    target: OverlayId,
    attached_pose: Affine3A,
    current: &mut Option<Affine3A>,
) {
    if let Some(world) = satellite_world_from_cmds(cmds, target, attached_pose) {
        *current = Some(world);
    }
}

#[must_use]
pub fn satellite_size_meters(target: OverlayId, cfg: &AppConfig) -> (f32, f32) {
    let (pw, ph) = satellite_dimensions_px(target);
    let w = satellite_width_meters(target, cfg.wrist.width_meters);
    let h = if pw == 0 {
        w
    } else {
        w * ph as f32 / pw as f32
    };
    (w, h)
}

#[must_use]
pub fn aim_at_overlay_uv(world: Affine3A, size: (f32, f32), uv: Vec2) -> ControllerSample {
    let (_, rot, _) = world.to_scale_rotation_translation();
    let pos = world.transform_point3(Vec3::new((uv.x - 0.5) * size.0, (0.5 - uv.y) * size.1, 0.3));
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(rot, pos),
        ..Default::default()
    }
}

#[must_use]
pub fn uv_px(x: f32, y: f32, width: f32, height: f32) -> Vec2 {
    Vec2::new(x / width, y / height)
}

/// Advances 20 ticks while tracking the latest transform of `target`.
pub fn settle_satellite(
    state: &mut AppState,
    cfg: &AppConfig,
    left: ControllerSample,
    now_ms: &mut u64,
    cmds: &mut CommandBuffer,
    target: OverlayId,
    world: &mut Option<Affine3A>,
) {
    for _ in 0..20 {
        *now_ms += 11;
        state.tick(&wrist_frame(*now_ms, left, ray_missing_all()), cfg, cmds);
        track_world(cmds, target, left.pose, world);
    }
}
