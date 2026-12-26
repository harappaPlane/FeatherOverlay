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

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn ray_hit(distance: f32) -> RayHit {
        RayHit {
            world_point: Vec3::ZERO,
            uv: Vec2::ZERO,
            world_normal: Vec3::ZERO,
            distance,
        }
    }

    #[test]
    fn consider_ignores_miss_when_best_is_none() {
        let mut best = None;
        consider(&mut best, OverlayId::Wrist, Some(ray_hit(0.5)), false);
        assert!(best.is_none());
    }

    #[test]
    fn consider_ignores_missing_hit_when_best_is_none() {
        let mut best = None;
        consider(&mut best, OverlayId::Wrist, None, true);
        assert!(best.is_none());
    }

    #[test]
    fn consider_accepts_valid_hit_when_best_is_none() {
        let mut best = None;
        consider(&mut best, OverlayId::Wrist, Some(ray_hit(0.5)), true);
        let (target, hit) = best.expect("valid hit should be stored");
        assert_eq!(target, OverlayId::Wrist);
        assert_eq!(hit.distance, 0.5);
    }

    #[test]
    fn consider_replaces_with_closer_hit() {
        let mut best = Some((OverlayId::Wrist, ray_hit(0.5)));
        consider(&mut best, OverlayId::WristMedia, Some(ray_hit(0.3)), true);
        let (target, hit) = best.expect("closer hit should be stored");
        assert_eq!(target, OverlayId::WristMedia);
        assert_eq!(hit.distance, 0.3);
    }

    #[test]
    fn consider_keeps_existing_on_equal_distance() {
        let mut best = Some((OverlayId::Wrist, ray_hit(0.5)));
        consider(&mut best, OverlayId::WristMedia, Some(ray_hit(0.3)), true);
        consider(&mut best, OverlayId::WristToast, Some(ray_hit(0.3)), true);
        let (target, hit) = best.expect("existing hit should remain");
        assert_eq!(target, OverlayId::WristMedia);
        assert_eq!(hit.distance, 0.3);
    }

    #[test]
    fn consider_keeps_existing_on_farther_hit() {
        let mut best = Some((OverlayId::Wrist, ray_hit(0.5)));
        consider(&mut best, OverlayId::WristMedia, Some(ray_hit(0.3)), true);
        consider(&mut best, OverlayId::WristBattery, Some(ray_hit(0.8)), true);
        let (target, hit) = best.expect("existing hit should remain");
        assert_eq!(target, OverlayId::WristMedia);
        assert_eq!(hit.distance, 0.3);
    }

    #[test]
    fn consider_keeps_existing_when_closer_hit_is_not_ok() {
        let mut best = Some((OverlayId::Wrist, ray_hit(0.5)));
        consider(&mut best, OverlayId::WristMedia, Some(ray_hit(0.3)), true);
        consider(&mut best, OverlayId::WristToast, Some(ray_hit(0.1)), false);
        let (target, hit) = best.expect("invalid hit should be ignored");
        assert_eq!(target, OverlayId::WristMedia);
        assert_eq!(hit.distance, 0.3);
    }
}
