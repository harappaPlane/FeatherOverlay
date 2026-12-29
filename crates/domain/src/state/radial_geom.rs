use glam::{Affine3A, Vec2, Vec3};

use crate::desktop_bar::{
    BAR4_MONITOR_BUTTON_PX, DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_TEX_HEIGHT,
    DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, RADIAL_SHORT_PRESS_MARGIN_PX,
};
use crate::math::{self, RayHit};
use crate::types::{FrameInput, Hand, LaserVisual, WindowId};

#[derive(Clone, Copy)]
pub(super) struct RadialCtx {
    pub(super) hand: Hand,
    pub(super) window_id: WindowId,
    pub(super) press_start_ms: u64,
    pub(super) selected: Option<u8>,
    pub(super) radial_pose: Affine3A,
}

pub(super) fn local_to_px(local: Vec2) -> Vec2 {
    let w = DESKTOP_BAR_WIDTH_METERS;
    let h = w / DESKTOP_BAR_ASPECT_RATIO;
    let tw = DESKTOP_BAR_TEX_WIDTH as f32;
    let th = DESKTOP_BAR_TEX_HEIGHT as f32;
    Vec2::new((local.x / w + 0.5) * tw, (0.5 - local.y / h) * th)
}

pub(super) fn px_to_local(px: Vec2) -> Vec2 {
    let w = DESKTOP_BAR_WIDTH_METERS;
    let h = w / DESKTOP_BAR_ASPECT_RATIO;
    let tw = DESKTOP_BAR_TEX_WIDTH as f32;
    let th = DESKTOP_BAR_TEX_HEIGHT as f32;
    Vec2::new((px.x / tw - 0.5) * w, (0.5 - px.y / th) * h)
}

pub(super) fn hit_from_plane(
    (distance, local_xy, world_point, world_normal): (f32, Vec2, Vec3, Vec3),
) -> RayHit {
    let w = DESKTOP_BAR_WIDTH_METERS;
    let h = w / DESKTOP_BAR_ASPECT_RATIO;
    RayHit {
        distance,
        uv: Vec2::new(local_xy.x / w + 0.5, 0.5 - local_xy.y / h),
        world_point,
        world_normal,
    }
}

pub(super) fn laser_with_hit(
    origin: Vec3,
    dir: Vec3,
    input: &FrameInput,
    hit: Option<RayHit>,
) -> LaserVisual {
    let hmd_pos = Vec3::from(input.hmd_pose.translation);
    math::compute_laser_visual(origin, dir, hmd_pos, hit)
}

pub(super) fn in_expanded_monitor_button(uv: Vec2) -> bool {
    let px = uv.x * DESKTOP_BAR_TEX_WIDTH as f32;
    let py = uv.y * DESKTOP_BAR_TEX_HEIGHT as f32;
    let (x, y, w, h) = BAR4_MONITOR_BUTTON_PX;
    let m = RADIAL_SHORT_PRESS_MARGIN_PX;
    px >= x as f32 - m && px <= (x + w) as f32 + m && py >= y as f32 - m && py <= (y + h) as f32 + m
}

pub(super) fn monitor_button_anchor(origin: Vec3, dir: Vec3, bar_pose: Affine3A) -> Vec2 {
    let (bx, by, bw, bh) = BAR4_MONITOR_BUTTON_PX;
    let min = Vec2::new(bx as f32, by as f32);
    let max = Vec2::new((bx + bw) as f32, (by + bh) as f32);
    match math::ray_intersect_plane(origin, dir, bar_pose) {
        Some((_, local_xy, _, _)) => px_to_local(local_to_px(local_xy).clamp(min, max)),
        None => px_to_local((min + max) * 0.5),
    }
}
