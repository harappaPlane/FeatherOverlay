use domain::{LASER_WIDTH_METERS, LaserVisual, MAX_RAY_LENGTH, math::laser_uv_v_max};
use glam::Affine3A;

use crate::error::{VrError, VrResult};
use crate::input::pose::affine_to_hmd_matrix34;
use crate::openvr_capi::{
    TRACKING_UNIVERSE_STANDING, VR_IVROverlay_FnTable, VR_OVERLAY_ERROR_NONE, VROverlayHandle_t,
    VRTextureBounds_t,
};
use crate::overlay::texture::set_overlay_texture_bounds;

/// Fixed physical width of the rigid laser billboard quad (`4mm`).
pub const LASER_QUAD_WIDTH_METERS: f32 = LASER_WIDTH_METERS;

/// Fixed maximum physical length of the rigid laser billboard quad (`4.0m`).
pub const LASER_QUAD_MAX_LENGTH_METERS: f32 = MAX_RAY_LENGTH;

/// Computes `VRTextureBounds_t` for the fixed-length laser quad from a precomputed `v_max`.
///
/// Clamps non-finite or out-of-range values into `[0.0, 1.0]`.
#[must_use]
pub fn laser_texture_bounds(v_max: f32) -> VRTextureBounds_t {
    let clamped = if v_max.is_finite() {
        v_max.clamp(0.0, 1.0)
    } else {
        0.0
    };
    VRTextureBounds_t {
        uMin: 0.0,
        vMin: 0.0,
        uMax: 1.0,
        vMax: clamped,
    }
}

/// Computes `VRTextureBounds_t` directly from a world hit distance `L` (`vMax = L / MAX_RAY_LENGTH`).
#[must_use]
pub fn laser_bounds_from_distance(hit_distance: f32) -> VRTextureBounds_t {
    laser_texture_bounds(laser_uv_v_max(hit_distance))
}

/// Verifies that a transform is rigid (unit-length orthonormal basis, no non-uniform scaling).
#[must_use]
pub fn is_rigid_transform(transform: Affine3A) -> bool {
    if !transform.is_finite() {
        return false;
    }
    let x = transform.matrix3.x_axis;
    let y = transform.matrix3.y_axis;
    let z = transform.matrix3.z_axis;
    let eps = 1e-3;
    (x.length() - 1.0).abs() <= eps
        && (y.length() - 1.0).abs() <= eps
        && (z.length() - 1.0).abs() <= eps
        && x.dot(y).abs() <= eps
        && y.dot(z).abs() <= eps
        && z.dot(x).abs() <= eps
}

/// Generates an RGBA8 laser beam texture (`width x height`) with a crisp cyan beam core.
#[must_use]
pub fn generate_laser_beam_rgba(width: u32, height: u32) -> Vec<u8> {
    let w = width.max(1);
    let h = height.max(1);
    let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..h {
        let v = y as f32 / (h.saturating_sub(1).max(1)) as f32;
        let alpha = ((1.0 - v * 0.25).clamp(0.0, 1.0) * 230.0) as u8;
        for x in 0..w {
            let idx = ((y * w + x) as usize) * 4;
            buf[idx] = 100;
            buf[idx + 1] = 210;
            buf[idx + 2] = 255;
            buf[idx + 3] = alpha;
        }
    }
    buf
}

/// Applies [`LaserVisual`] to the fixed-size rigid laser overlay using UV cropping only.
///
/// Never applies non-uniform scaling to `HmdMatrix34_t`.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn apply_laser_visual(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    visual: &LaserVisual,
) -> VrResult<()> {
    // SAFETY: Guaranteed by caller.
    let ovr = unsafe { &*overlay_fn };

    if !visual.visible || !visual.v_max.is_finite() || visual.v_max <= 0.0 {
        let hide_fn = ovr.HideOverlay.ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::HideOverlay",
            code: -1,
        })?;
        // SAFETY: Valid overlay handle.
        let err = unsafe { hide_fn(laser_handle) };
        if err != VR_OVERLAY_ERROR_NONE {
            return Err(VrError::OverlayError {
                op: "HideOverlay(laser)",
                code: err,
            });
        }
        return Ok(());
    }

    if !is_rigid_transform(visual.transform) {
        return Err(VrError::InvalidArgument(
            "laser transform must be rigid (no non-uniform scale)",
        ));
    }

    let bounds = laser_texture_bounds(visual.v_max);
    // SAFETY: `overlay_fn` is valid.
    unsafe { set_overlay_texture_bounds(overlay_fn, laser_handle, &bounds)? };

    let set_abs = ovr
        .SetOverlayTransformAbsolute
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::SetOverlayTransformAbsolute",
            code: -1,
        })?;
    let mat = affine_to_hmd_matrix34(visual.transform);
    // SAFETY: `mat` is a valid `HmdMatrix34_t`.
    let err = unsafe { set_abs(laser_handle, TRACKING_UNIVERSE_STANDING, &mat) };
    if err != VR_OVERLAY_ERROR_NONE {
        return Err(VrError::OverlayError {
            op: "SetOverlayTransformAbsolute(laser)",
            code: err,
        });
    }

    let show_fn = ovr.ShowOverlay.ok_or(VrError::InterfaceUnavailable {
        name: "IVROverlay::ShowOverlay",
        code: -1,
    })?;
    // SAFETY: Valid overlay handle.
    let err = unsafe { show_fn(laser_handle) };
    if err != VR_OVERLAY_ERROR_NONE {
        return Err(VrError::OverlayError {
            op: "ShowOverlay(laser)",
            code: err,
        });
    }
    Ok(())
}
