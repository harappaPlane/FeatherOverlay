use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Vec2, Vec3};

use crate::types::MAX_MONITORS;

use super::layout::{DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS};

/// Texture-space center `(x, y)` of the `640 x 480` radial menu texture.
pub const RADIAL_CENTER_PX: (f32, f32) = (320.0, 240.0);
/// Outer radius in pixels of the radial menu ring.
pub const RADIAL_OUTER_RADIUS_PX: f32 = 176.0;
/// Default deadzone radius in pixels.
pub const RADIAL_DEADZONE_DEFAULT_PX: u32 = 56;
/// Deadzone shrink applied while a sector is already selected.
pub const RADIAL_DEADZONE_HYSTERESIS_PX: f32 = 8.0;
/// Angular hysteresis in radians (5 degrees) around a selected sector center.
pub const RADIAL_ANGLE_HYSTERESIS_RAD: f32 = 0.087_266_46;
/// Local `+Z` offset in meters of the radial overlay above the bar plane.
pub const RADIAL_Z_OFFSET_M: f32 = 0.015;
/// Short-press margin in pixels around the monitor switch button.
pub const RADIAL_SHORT_PRESS_MARGIN_PX: f32 = 16.0;
/// Dirty rect `(x, y, w, h)` covering the radial menu texture.
pub const RADIAL_DIRTY_RECT_PX: (u32, u32, u32, u32) = (140, 60, 360, 360);

/// Selects the radial sector index for `offset_px` relative to the menu center.
#[must_use]
pub fn radial_select_sector(
    offset_px: Vec2,
    monitor_count: usize,
    deadzone_px: f32,
    prev_selected: Option<usize>,
) -> Option<usize> {
    if !offset_px.is_finite() || !deadzone_px.is_finite() || monitor_count < 2 {
        return None;
    }
    let count = monitor_count.min(MAX_MONITORS);
    let dz = deadzone_px.clamp(20.0, 120.0);
    let r = offset_px.length();
    let threshold = if prev_selected.is_some() {
        (dz - RADIAL_DEADZONE_HYSTERESIS_PX).max(0.0)
    } else {
        dz
    };
    if !r.is_finite() || r < threshold {
        return None;
    }
    let angle = offset_px.x.atan2(-offset_px.y).rem_euclid(TAU);
    let span = TAU / count as f32;
    if let Some(prev) = prev_selected.filter(|&p| p < count) {
        let center = prev as f32 * span;
        let diff = (angle - center + PI).rem_euclid(TAU) - PI;
        if diff.abs() <= span * 0.5 + RADIAL_ANGLE_HYSTERESIS_RAD {
            return Some(prev);
        }
    }
    let shifted = (angle + span * 0.5).rem_euclid(TAU);
    Some(((shifted / span).floor() as usize) % count)
}

/// Returns `(start, end, mid)` angles in radians (clockwise from 12 o'clock) for sector `idx`.
#[must_use]
pub fn radial_sector_angles(idx: usize, monitor_count: usize) -> Option<(f32, f32, f32)> {
    if monitor_count < 2 || idx >= monitor_count.min(MAX_MONITORS) {
        return None;
    }
    let count = monitor_count.min(MAX_MONITORS);
    let span = TAU / count as f32;
    let mid = idx as f32 * span;
    Some((mid - span * 0.5, mid + span * 0.5, mid))
}

/// Shifts `bar_pose` in its local XY plane so the texture center aligns with the anchor.
#[must_use]
pub fn radial_overlay_pose(bar_pose: Affine3A, anchor_local_xy_m: Vec2) -> Affine3A {
    if !bar_pose.is_finite() {
        return Affine3A::from_translation(Vec3::new(0.0, 0.0, RADIAL_Z_OFFSET_M));
    }
    let anchor = if anchor_local_xy_m.is_finite() {
        anchor_local_xy_m
    } else {
        Vec2::ZERO
    };
    let half_w = DESKTOP_BAR_WIDTH_METERS * 0.5;
    let half_h = half_w / DESKTOP_BAR_ASPECT_RATIO;
    let x = anchor.x.clamp(-half_w, half_w);
    let y = anchor.y.clamp(-half_h, half_h);
    bar_pose * Affine3A::from_translation(Vec3::new(x, y, RADIAL_Z_OFFSET_M))
}
