use domain::LaserVisual;

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{VR_IVROverlay_FnTable, VROverlayHandle_t};
use crate::overlay::laser::{
    is_rigid_transform, laser_dot_transform_on_surface, laser_texture_bounds,
};
use crate::overlay::raw::{set_transform_absolute, set_visible};
use crate::overlay::texture::set_overlay_texture_bounds;

/// Cached visibility state of the laser beam and hit-point dot overlays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaserVisibilityCache {
    pub beam_visible: bool,
    pub dot_visible: bool,
}

unsafe fn set_beam_visible(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    next: bool,
    cache: &mut LaserVisibilityCache,
) -> VrResult<()> {
    if cache.beam_visible != next {
        unsafe { set_visible(overlay_fn, handle, next)? };
        cache.beam_visible = next;
    }
    Ok(())
}

unsafe fn set_dot_visible(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    next: bool,
    cache: &mut LaserVisibilityCache,
) -> VrResult<()> {
    if cache.dot_visible != next {
        unsafe { set_visible(overlay_fn, handle, next)? };
        cache.dot_visible = next;
    }
    Ok(())
}

/// Applies [`LaserVisual`] while only issuing `ShowOverlay`/`HideOverlay` IPC on
/// visibility transitions recorded in `cache`.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn apply_laser_visual_cached(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
    visual: &LaserVisual,
    cache: &mut LaserVisibilityCache,
) -> VrResult<()> {
    unsafe {
        apply_laser_visual_cached_opts(
            overlay_fn,
            laser_handle,
            laser_dot_handle,
            visual,
            true,
            cache,
        )
    }
}

/// Applies [`LaserVisual`] with optional laser beam suppression (`show_beam = false`
/// hides the beam quad while keeping the hit-point indicator dot visible).
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn apply_laser_visual_cached_opts(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
    visual: &LaserVisual,
    show_beam: bool,
    cache: &mut LaserVisibilityCache,
) -> VrResult<()> {
    if !visual.visible || !visual.v_max.is_finite() || visual.v_max <= 0.0 {
        unsafe { set_beam_visible(overlay_fn, laser_handle, false, cache)? };
        unsafe { set_dot_visible(overlay_fn, laser_dot_handle, false, cache)? };
        return Ok(());
    }

    if !is_rigid_transform(visual.transform) {
        return Err(VrError::InvalidArgument(
            "laser transform must be rigid (no non-uniform scale)",
        ));
    }

    if show_beam {
        let bounds = laser_texture_bounds(visual.v_max);
        unsafe {
            set_overlay_texture_bounds(overlay_fn, laser_handle, &bounds)?;
            set_transform_absolute(overlay_fn, laser_handle, visual.transform)?;
            set_beam_visible(overlay_fn, laser_handle, true, cache)?;
        }
    } else {
        unsafe { set_beam_visible(overlay_fn, laser_handle, false, cache)? };
    }

    if let Some(hit_pt) = visual.hit_point
        && hit_pt.is_finite()
    {
        let dot_transform =
            laser_dot_transform_on_surface(visual.transform, hit_pt, visual.hit_normal);
        unsafe {
            set_transform_absolute(overlay_fn, laser_dot_handle, dot_transform)?;
            set_dot_visible(overlay_fn, laser_dot_handle, true, cache)?;
        }
    } else {
        unsafe { set_dot_visible(overlay_fn, laser_dot_handle, false, cache)? };
    }
    Ok(())
}
