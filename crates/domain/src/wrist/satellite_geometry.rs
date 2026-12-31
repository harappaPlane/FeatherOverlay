use glam::{Affine3A, Vec3};

use crate::types::OverlayId;

use super::satellites::{BATTERY_SLIDE_X_M, MEDIA_SLIDE_Y_M, SATELLITE_GAP_PX, TOAST_SLIDE_X_M};
use super::{
    WRIST_BATTERY_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH,
    WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
};

#[must_use]
pub fn satellite_width_meters(target: OverlayId, wrist_width: f32) -> f32 {
    if !wrist_width.is_finite() || wrist_width <= 0.0 {
        return 0.0;
    }
    match target {
        OverlayId::WristMedia => wrist_width,
        OverlayId::WristBattery | OverlayId::WristToast => wrist_width * (424.0 / 512.0),
        _ => wrist_width,
    }
}

#[must_use]
pub fn satellite_local_offset(target: OverlayId, wrist_width: f32, eased: f32) -> Vec3 {
    if !wrist_width.is_finite() || wrist_width <= 0.0 {
        return Vec3::ZERO;
    }
    let px_to_m = wrist_width / WRIST_TEX_WIDTH as f32;
    let top_of_wrist = (WRIST_TEX_HEIGHT as f32 * 0.5) * px_to_m;
    let clock_dock_center_y = 0.0;
    let e = if eased.is_finite() {
        eased.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let slide = 1.0 - e;
    match target {
        OverlayId::WristMedia => Vec3::new(
            0.0,
            top_of_wrist + (SATELLITE_GAP_PX + WRIST_MEDIA_TEX_HEIGHT as f32 * 0.5) * px_to_m
                - slide * MEDIA_SLIDE_Y_M,
            0.0,
        ),
        OverlayId::WristBattery => Vec3::new(
            wrist_width * 0.5 + (SATELLITE_GAP_PX + WRIST_BATTERY_TEX_WIDTH as f32 * 0.5) * px_to_m
                - slide * BATTERY_SLIDE_X_M,
            clock_dock_center_y,
            0.0,
        ),
        OverlayId::WristToast => Vec3::new(
            -wrist_width * 0.5 - (SATELLITE_GAP_PX + WRIST_TOAST_TEX_WIDTH as f32 * 0.5) * px_to_m
                + slide * TOAST_SLIDE_X_M,
            (top_of_wrist - WRIST_TEX_HEIGHT as f32 * px_to_m)
                + (WRIST_TOAST_TEX_HEIGHT as f32 * 0.5) * px_to_m,
            0.0,
        ),
        _ => Vec3::ZERO,
    }
}

#[must_use]
pub fn satellite_relative_transform(
    wrist_rel: Affine3A,
    target: OverlayId,
    wrist_width: f32,
    eased: f32,
) -> Affine3A {
    wrist_rel * Affine3A::from_translation(satellite_local_offset(target, wrist_width, eased))
}

#[must_use]
pub fn satellite_world_transform(
    wrist_world: Affine3A,
    target: OverlayId,
    wrist_width: f32,
    eased: f32,
) -> Affine3A {
    wrist_world * Affine3A::from_translation(satellite_local_offset(target, wrist_width, eased))
}
