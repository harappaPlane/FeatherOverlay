use domain::{LASER_WIDTH_METERS, LaserVisual, MAX_RAY_LENGTH, Rgba8, math::laser_uv_v_max};
use glam::{Affine3A, Mat3, Vec3};

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{VR_IVROverlay_FnTable, VROverlayHandle_t, VRTextureBounds_t};
pub use crate::overlay::laser_ops::{clear_laser_textures, submit_laser_d3d11_textures};
pub use crate::overlay::laser_tex::{
    DEFAULT_LASER_COLOR, generate_laser_beam_bgra_colored, generate_laser_beam_rgba,
    generate_laser_beam_rgba_colored, generate_laser_dot_bgra_colored, generate_laser_dot_rgba,
    generate_laser_dot_rgba_colored,
};
pub use crate::overlay::laser_visibility::{
    LaserVisibilityCache, apply_laser_visual_cached, apply_laser_visual_cached_opts,
};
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
/// Computes the rigid transform for the laser hit indicator dot (fallback facing `-ray_dir`).
#[must_use]
pub fn laser_dot_transform(beam_transform: Affine3A, hit_point: Vec3) -> Affine3A {
    laser_dot_transform_on_surface(beam_transform, hit_point, None)
}

/// Computes a rigid transform for the hit indicator dot lying flush against `hit_normal`
/// (falling back to `-ray_dir` from `beam_transform` when `hit_normal` is absent/invalid).
#[must_use]
pub fn laser_dot_transform_on_surface(
    beam_transform: Affine3A,
    hit_point: Vec3,
    hit_normal: Option<Vec3>,
) -> Affine3A {
    let dot_z = match hit_normal {
        Some(n) if n.is_finite() && n.length_squared() > 1e-8 => n.normalize(),
        _ => Vec3::from(beam_transform.matrix3.y_axis).normalize_or(Vec3::Z),
    };
    let seed_x = if dot_z.dot(Vec3::X).abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let dot_y = dot_z.cross(seed_x).normalize_or(Vec3::Y);
    let dot_x = dot_y.cross(dot_z).normalize_or(Vec3::X);
    let pos = hit_point + dot_z * LASER_DOT_Z_OFFSET_METERS;
    Affine3A::from_mat3_translation(Mat3::from_cols(dot_x, dot_y, dot_z), pos)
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
        let dot_transform =
            laser_dot_transform_on_surface(visual.transform, hit_pt, visual.hit_normal);
        unsafe {
            set_transform_absolute(overlay_fn, laser_dot_handle, dot_transform)?;
            set_visible(overlay_fn, laser_dot_handle, true)?;
        }
    } else {
        unsafe { set_visible(overlay_fn, laser_dot_handle, false)? };
    }
    Ok(())
}
/// Uploads themed 2-split laser beam (`2 x 4000`) and hit dot (`32 x 32`) RGBA8 textures.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn set_laser_color_textures(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
    color: Rgba8,
) -> VrResult<()> {
    let mut beam = generate_laser_beam_rgba_colored(LASER_TEX_WIDTH, LASER_TEX_HEIGHT, color);
    let mut dot = generate_laser_dot_rgba_colored(LASER_DOT_TEX_SIZE, color);
    unsafe {
        set_overlay_raw_rgba(
            overlay_fn,
            laser_handle,
            &mut beam,
            LASER_TEX_WIDTH,
            LASER_TEX_HEIGHT,
        )?;
        set_overlay_raw_rgba(
            overlay_fn,
            laser_dot_handle,
            &mut dot,
            LASER_DOT_TEX_SIZE,
            LASER_DOT_TEX_SIZE,
        )?;
    }
    Ok(())
}

/// Configures geometry for the 2-split laser beam (`2 x 4000`, `4mm` wide) and hit dot
/// (`32 x 32`, `12mm` wide). Textures are submitted separately via D3D11.
pub(crate) unsafe fn init_laser_overlays(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
) -> VrResult<()> {
    let bounds = laser_texture_bounds(0.0);
    unsafe {
        set_overlay_texture_bounds(overlay_fn, laser_handle, &bounds)?;
        set_width(overlay_fn, laser_handle, LASER_QUAD_WIDTH_METERS)?;
        set_width(overlay_fn, laser_dot_handle, LASER_DOT_WIDTH_METERS)?;
    }
    Ok(())
}
