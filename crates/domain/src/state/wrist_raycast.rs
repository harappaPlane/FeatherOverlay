use glam::{Affine3A, Vec3};

use crate::math::{self, RayHit};
use crate::types::{Hand, OverlayId};
use crate::wrist::{
    WRIST_ASPECT_RATIO, is_wrist_opaque_uv, is_wrist_toast_opaque_uv, satellite_dimensions_px,
    satellite_width_meters, satellite_world_transform,
};

use super::AppState;
use super::wrist_satellites::satellite_target;

fn consider(
    best: &mut Option<(OverlayId, RayHit)>,
    target: OverlayId,
    hit: Option<RayHit>,
    ok: bool,
) {
    if ok
        && let Some(h) = hit
        && best.is_none_or(|(_, prev)| h.distance < prev.distance)
    {
        *best = Some((target, h));
    }
}

pub(super) fn raycast_wrist_surfaces(
    state: &AppState,
    opp_hand: Hand,
    origin: Vec3,
    dir: Vec3,
    wrist_world: Affine3A,
) -> Option<(Hand, OverlayId, RayHit)> {
    let width = state.config.wrist.width_meters;
    let mut best: Option<(OverlayId, RayHit)> = None;

    let wrist_h = width / WRIST_ASPECT_RATIO;
    let wrist_hit = math::ray_intersect_overlay(origin, dir, wrist_world, width, wrist_h);
    let wrist_ok = wrist_hit.is_some_and(|h| is_wrist_opaque_uv(h.uv, state.wrist.view));
    consider(&mut best, OverlayId::Wrist, wrist_hit, wrist_ok);

    for idx in 0..3 {
        let target = satellite_target(idx);
        if !super::wrist_satellites::sat_interactive(state, idx) {
            continue;
        }
        let (pw, ph) = satellite_dimensions_px(target);
        let sw = satellite_width_meters(target, width);
        let sh = sw * ph as f32 / pw as f32;
        let eased = super::wrist_satellites::sat_eased(state, idx);
        let tf = satellite_world_transform(wrist_world, target, width, eased);
        let hit = math::ray_intersect_overlay(origin, dir, tf, sw, sh);
        let ok = match (target, hit) {
            (OverlayId::WristToast, Some(h)) => {
                is_wrist_toast_opaque_uv(h.uv, state.wrist.toast_list.visible_count())
            }
            (_, Some(_)) => true,
            _ => false,
        };
        consider(&mut best, target, hit, ok);
    }
    best.map(|(target, hit)| (opp_hand, target, hit))
}
