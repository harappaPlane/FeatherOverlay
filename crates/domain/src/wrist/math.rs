use glam::{Affine3A, EulerRot, Quat, Vec3};

use crate::config::WristConfig;
use crate::types::{DeviceBattery, MAX_TRACKED_DEVICES};

/// Computes the controller-relative transform for the wrist watch overlay.
#[must_use]
pub fn wrist_relative_transform(cfg: &WristConfig) -> Affine3A {
    let rot = Quat::from_euler(
        EulerRot::YXZ,
        cfg.rotation_y_deg.to_radians(),
        cfg.rotation_x_deg.to_radians(),
        cfg.rotation_z_deg.to_radians(),
    );
    Affine3A::from_rotation_translation(rot, Vec3::new(cfg.offset_x, cfg.offset_y, cfg.offset_z))
}

/// Computes the world-space transform of the wrist watch overlay from the attached controller.
#[must_use]
pub fn wrist_world_transform(controller_pose: Affine3A, cfg: &WristConfig) -> Affine3A {
    controller_pose * wrist_relative_transform(cfg)
}

/// Computes `N_wrist . V_to_hmd` between wrist normal (`+Z`) and unit direction toward the HMD.
#[must_use]
pub fn wrist_gaze_dot(wrist_world: Affine3A, hmd_pos: Vec3) -> f32 {
    let normal = wrist_world.transform_vector3(Vec3::Z).normalize_or_zero();
    let to_hmd = (hmd_pos - Vec3::from(wrist_world.translation)).normalize_or_zero();
    normal.dot(to_hmd)
}

/// Evaluates wrist watch visibility using gaze angle hysteresis (`show_angle_deg` / `hide_angle_deg`).
#[must_use]
pub fn update_wrist_visibility(
    currently_visible: bool,
    wrist_world: Affine3A,
    hmd_pos: Vec3,
    cfg: &WristConfig,
) -> bool {
    if !cfg.enabled || !wrist_world.is_finite() || !hmd_pos.is_finite() {
        return false;
    }
    let dot = wrist_gaze_dot(wrist_world, hmd_pos);
    if !dot.is_finite() {
        return false;
    }
    let deg = if currently_visible {
        cfg.hide_angle_deg
    } else {
        cfg.show_angle_deg
    };
    dot >= deg.to_radians().cos() - 1e-6
}

/// Normalizes a [`DeviceBattery`] sample into `(present, percent_0_to_100, is_charging)`
/// so `NaN`/non-finite values map to `0%` and sub-1% noise does not trigger redraws.
#[must_use]
pub fn normalize_battery(b: DeviceBattery) -> (bool, u8, bool) {
    let pct = if b.level.is_finite() {
        (b.level.clamp(0.0, 1.0) * 100.0).round() as u8
    } else {
        0
    };
    (b.present, pct, b.is_charging)
}

/// Returns `true` when any tracked device's normalized battery display status changed.
#[must_use]
pub fn batteries_changed(
    prev: &[DeviceBattery; MAX_TRACKED_DEVICES],
    curr: &[DeviceBattery; MAX_TRACKED_DEVICES],
) -> bool {
    prev.iter()
        .zip(curr.iter())
        .any(|(&a, &b)| normalize_battery(a) != normalize_battery(b))
}
