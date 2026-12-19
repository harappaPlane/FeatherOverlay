use domain::{LASER_WIDTH_METERS, LaserVisual, MAX_RAY_LENGTH, math::laser_uv_v_max};
use glam::{Affine3A, Mat3, Vec3};

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{VR_IVROverlay_FnTable, VROverlayHandle_t, VRTextureBounds_t};
pub use crate::overlay::laser_visibility::{LaserVisibilityCache, apply_laser_visual_cached};
use crate::overlay::raw::{set_transform_absolute, set_visible, set_width};
use crate::overlay::texture::{set_overlay_raw_rgba, set_overlay_texture_bounds};

/// Fixed physical width of the rigid laser billboard quad (`4mm`).
pub const LASER_QUAD_WIDTH_METERS: f32 = LASER_WIDTH_METERS;

/// Fixed maximum physical length of the rigid laser billboard quad (`4.0m`).
pub const LASER_QUAD_MAX_LENGTH_METERS: f32 = MAX_RAY_LENGTH;

/// Pixel dimensions of the 2-split laser beam texture (`2 x 4000`).
/// With fixed `vMax - vMin = 0.5`, OpenVR crops `2 x 2000` (`1:1000`),
/// giving physical height `0.004m * 1000 = 4.0m` (`MAX_RAY_LENGTH`).
pub const LASER_TEX_WIDTH: u32 = 2;
pub const LASER_TEX_HEIGHT: u32 = 4000;

/// Pixel size and physical diameter (`12mm`) of the circular hit-point indicator dot.
pub const LASER_DOT_TEX_SIZE: u32 = 32;
pub const LASER_DOT_WIDTH_METERS: f32 = 0.012;

/// Forward offset (`2mm`) along the HMD-facing normal to prevent Z-fighting with target overlays.
pub const LASER_DOT_Z_OFFSET_METERS: f32 = 0.002;
/// Computes fixed-span (`vMax - vMin == 0.5`) sliding UV bounds for the 2-split laser texture.
///
/// The upper half of the texture (`v in [0.0, 0.5)`) is opaque cyan and the lower half
/// (`v in [0.5, 1.0]`) is fully transparent. Sliding a 0.5-height window places the `v = 0.5`
/// cutoff at normalized distance `r = v_max` along the rigid 4.0m quad without distorting aspect.
#[must_use]
pub fn laser_texture_bounds(v_max: f32) -> VRTextureBounds_t {
    let r = if v_max.is_finite() {
        v_max.clamp(0.0, 1.0)
    } else {
        0.0
    };
    VRTextureBounds_t {
        uMin: 0.0,
        vMin: 0.5 * (1.0 - r),
        uMax: 1.0,
        vMax: 1.0 - 0.5 * r,
    }
}
/// Computes `VRTextureBounds_t` directly from a world hit distance `L`.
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

/// Computes the rigid HMD-facing transform for the laser hit indicator dot.
#[must_use]
pub fn laser_dot_transform(beam_transform: Affine3A, hit_point: Vec3) -> Affine3A {
    let dot_z = Vec3::from(beam_transform.matrix3.y_axis).normalize_or(Vec3::Z);
    let seed_x = Vec3::from(beam_transform.matrix3.x_axis).normalize_or(Vec3::X);
    let dot_y = dot_z.cross(seed_x).normalize_or(Vec3::Y);
    let dot_x = dot_y.cross(dot_z).normalize_or(Vec3::X);
    let pos = hit_point + dot_z * LASER_DOT_Z_OFFSET_METERS;
    Affine3A::from_mat3_translation(Mat3::from_cols(dot_x, dot_y, dot_z), pos)
}

/// Generates a 2-split RGBA8 laser beam texture (`width x height`):
/// upper half (`y < h / 2`) is opaque cyan, lower half (`y >= h / 2`) is transparent cyan
/// `[100, 210, 255, 0]` to avoid dark bilinear-filter halos.
#[must_use]
pub fn generate_laser_beam_rgba(width: u32, height: u32) -> Vec<u8> {
    let w = width.max(1);
    let h = height.max(1);
    let half = h / 2;
    let mut buf = [100u8, 210, 255, 0].repeat((w as usize) * (h as usize));
    for y in 0..half {
        for x in 0..w {
            let idx = ((y * w + x) as usize) * 4;
            buf[idx..idx + 4].copy_from_slice(&[100, 210, 255, 255]);
        }
    }
    buf
}

/// Generates a circular RGBA8 hit-point dot texture (`size x size`) with an opaque core
/// and fully transparent outer corners.
#[must_use]
pub fn generate_laser_dot_rgba(size: u32) -> Vec<u8> {
    let s = size.max(1);
    if s == 1 {
        return vec![235, 250, 255, 255];
    }
    let mut buf = [100u8, 210, 255, 0].repeat((s as usize) * (s as usize));
    let center = (s as f32 - 1.0) * 0.5;
    for y in 0..s {
        let dy = y as f32 - center;
        for x in 0..s {
            let dx = x as f32 - center;
            let norm_r = (dx * dx + dy * dy).sqrt() / center;
            let idx = ((y * s + x) as usize) * 4;
            if norm_r <= 0.55 {
                buf[idx..idx + 4].copy_from_slice(&[235, 250, 255, 255]);
            } else if norm_r <= 0.85 {
                buf[idx..idx + 4].copy_from_slice(&[100, 210, 255, 255]);
            } else if norm_r < 0.98 {
                let t = ((0.98 - norm_r) / 0.13).clamp(0.0, 1.0);
                buf[idx..idx + 4].copy_from_slice(&[100, 210, 255, (t * 255.0).round() as u8]);
            }
        }
    }
    buf
}

/// Applies [`LaserVisual`] to the rigid laser beam quad and hit indicator dot overlays.
///
/// Never applies non-uniform scaling to `HmdMatrix34_t`.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn apply_laser_visual(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
    visual: &LaserVisual,
) -> VrResult<()> {
    if !visual.visible || !visual.v_max.is_finite() || visual.v_max <= 0.0 {
        unsafe { set_visible(overlay_fn, laser_handle, false)? };
        unsafe { set_visible(overlay_fn, laser_dot_handle, false)? };
        return Ok(());
    }

    if !is_rigid_transform(visual.transform) {
        return Err(VrError::InvalidArgument(
            "laser transform must be rigid (no non-uniform scale)",
        ));
    }

    let bounds = laser_texture_bounds(visual.v_max);
    unsafe {
        set_overlay_texture_bounds(overlay_fn, laser_handle, &bounds)?;
        set_transform_absolute(overlay_fn, laser_handle, visual.transform)?;
        set_visible(overlay_fn, laser_handle, true)?;
    }

    if let Some(hit_pt) = visual.hit_point
        && hit_pt.is_finite()
    {
        let dot_transform = laser_dot_transform(visual.transform, hit_pt);
        unsafe {
            set_transform_absolute(overlay_fn, laser_dot_handle, dot_transform)?;
            set_visible(overlay_fn, laser_dot_handle, true)?;
        }
    } else {
        unsafe { set_visible(overlay_fn, laser_dot_handle, false)? };
    }
    Ok(())
}

/// Uploads the 2-split laser beam (`2 x 4000`, `4mm` wide) and hit dot (`32 x 32`, `12mm` wide).
pub(crate) unsafe fn init_laser_overlays(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
) -> VrResult<()> {
    let mut beam = generate_laser_beam_rgba(LASER_TEX_WIDTH, LASER_TEX_HEIGHT);
    let bounds = laser_texture_bounds(0.0);
    let mut dot = generate_laser_dot_rgba(LASER_DOT_TEX_SIZE);
    unsafe {
        set_overlay_raw_rgba(
            overlay_fn,
            laser_handle,
            &mut beam,
            LASER_TEX_WIDTH,
            LASER_TEX_HEIGHT,
        )?;
        set_overlay_texture_bounds(overlay_fn, laser_handle, &bounds)?;
        set_width(overlay_fn, laser_handle, LASER_QUAD_WIDTH_METERS)?;
        set_overlay_raw_rgba(
            overlay_fn,
            laser_dot_handle,
            &mut dot,
            LASER_DOT_TEX_SIZE,
            LASER_DOT_TEX_SIZE,
        )?;
        set_width(overlay_fn, laser_dot_handle, LASER_DOT_WIDTH_METERS)?;
    }
    Ok(())
}
