pub mod laser;
mod laser_tex;
mod laser_visibility;
mod lifecycle;
mod raw;
pub mod texture;

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Arc;

use domain::{DeviceRole, LaserVisual, OverlayId, Rgba8};
use glam::Affine3A;

use crate::context::VrContext;
use crate::error::{VrError, VrResult};
use crate::openvr_capi::{INVALID_OVERLAY_HANDLE, TrackedDeviceIndex_t, VROverlayHandle_t};
use crate::overlay::laser::LaserVisibilityCache;
use crate::overlay::texture::{clear_overlay_texture, submit_d3d11_texture};

pub use lifecycle::{
    CONTENT_OVERLAY_COUNT, LASER_DOT_SLOT_INDEX, LASER_SLOT_INDEX, OVERLAY_SLOT_COUNT,
    content_overlay_ids, is_premultiplied_overlay, overlay_slot_index,
};

/// Manages the lifecycle, transforms, visibility, and textures of up to 23 flat OpenVR overlays.
///
/// Holds an [`Arc<VrContext>`] so [`OverlayManager::drop`] always destroys all overlays
/// before [`VrContext::drop`] invokes `VR_ShutdownInternal` and unloads `openvr_api.dll`.
/// Strictly flat planes in MVP (never configures curvature).
pub struct OverlayManager {
    ctx: Arc<VrContext>,
    handles: [VROverlayHandle_t; OVERLAY_SLOT_COUNT],
    laser_vis: Cell<LaserVisibilityCache>,
}

impl OverlayManager {
    /// Returns the OpenVR handle for a logical [`OverlayId`], or `Err(VrError::InvalidArgument)`
    /// when `WindowId >= MAX_DESKTOP_WINDOWS`.
    pub fn try_handle(&self, id: OverlayId) -> VrResult<VROverlayHandle_t> {
        let idx = overlay_slot_index(id)
            .ok_or(VrError::InvalidArgument("overlay window_id out of range"))?;
        Ok(self.handles[idx])
    }

    /// Returns the OpenVR handle for a logical [`OverlayId`], or [`INVALID_OVERLAY_HANDLE`]
    /// when `WindowId >= MAX_DESKTOP_WINDOWS`.
    #[must_use]
    pub const fn handle(&self, id: OverlayId) -> VROverlayHandle_t {
        match overlay_slot_index(id) {
            Some(idx) => self.handles[idx],
            None => INVALID_OVERLAY_HANDLE,
        }
    }

    /// Returns the OpenVR handle for the laser beam overlay.
    #[must_use]
    pub const fn laser_handle(&self) -> VROverlayHandle_t {
        self.handles[LASER_SLOT_INDEX]
    }

    /// Returns the OpenVR handle for the laser hit-point indicator dot overlay.
    #[must_use]
    pub const fn laser_dot_handle(&self) -> VROverlayHandle_t {
        self.handles[LASER_DOT_SLOT_INDEX]
    }

    /// Shows or hides an overlay.
    pub fn set_visible(&self, id: OverlayId, visible: bool) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe { raw::set_visible(self.ctx.overlay_fn(), handle, visible) }
    }

    /// Sets an overlay's physical width in meters (flat aspect-preserving quad).
    pub fn set_width_meters(&self, id: OverlayId, width_meters: f32) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe { raw::set_width(self.ctx.overlay_fn(), handle, width_meters) }
    }

    /// Sets an overlay's alpha opacity (`0.0..=1.0`).
    pub fn set_alpha(&self, id: OverlayId, alpha: f32) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe { raw::set_alpha(self.ctx.overlay_fn(), handle, alpha) }
    }

    /// Sets an overlay's world-space standing transform.
    pub fn set_transform_absolute(&self, id: OverlayId, transform: Affine3A) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe { raw::set_transform_absolute(self.ctx.overlay_fn(), handle, transform) }
    }

    /// Attaches an overlay relative to a specific OpenVR tracked device index.
    pub fn set_transform_tracked_device(
        &self,
        id: OverlayId,
        device_index: TrackedDeviceIndex_t,
        transform: Affine3A,
    ) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe {
            raw::set_transform_tracked_device(
                self.ctx.overlay_fn(),
                handle,
                device_index,
                transform,
            )
        }
    }

    /// Attaches an overlay relative to a logical [`DeviceRole`].
    pub fn set_transform_for_role(
        &self,
        id: OverlayId,
        role: DeviceRole,
        transform: Affine3A,
    ) -> VrResult<()> {
        let _ = self.try_handle(id)?;
        let idx = unsafe { raw::resolve_device_index(self.ctx.system_fn(), role) }
            .ok_or(VrError::InvalidArgument("tracked device role unavailable"))?;
        self.set_transform_tracked_device(id, idx, transform)
    }

    /// Submits a D3D11 texture pointer to the target overlay.
    ///
    /// # Safety
    /// `raw_ptr` must be a valid `ID3D11Texture2D*` kept alive until OpenVR releases it.
    pub unsafe fn submit_d3d11_texture(&self, id: OverlayId, raw_ptr: *mut c_void) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe { submit_d3d11_texture(self.ctx.overlay_fn(), handle, raw_ptr, None) }
    }

    /// Clears the bound texture on an overlay (use before releasing resized GPU textures).
    pub fn clear_texture(&self, id: OverlayId) -> VrResult<()> {
        let handle = self.try_handle(id)?;
        unsafe { clear_overlay_texture(self.ctx.overlay_fn(), handle) }
    }

    /// Clears bound textures on all 21 content overlays (`Desktop(0..8)`, `DesktopBar(0..8)`,
    /// `Keyboard`, `Wrist`, `WristMedia`, `WristBattery`, `WristToast`) for safe shutdown or reset.
    pub fn clear_all_textures(&self) -> VrResult<()> {
        let mut first_err = None;
        for id in content_overlay_ids() {
            if let Err(err) = self.clear_texture(id)
                && first_err.is_none()
            {
                first_err = Some(err);
            }
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    /// Replaces both laser beam and hit-dot overlay textures with `color` via `SetOverlayRaw`.
    pub fn set_laser_color(&self, color: Rgba8) -> VrResult<()> {
        unsafe {
            crate::overlay::laser::set_laser_color_textures(
                self.ctx.overlay_fn(),
                self.laser_handle(),
                self.laser_dot_handle(),
                color,
            )
        }
    }

    /// Updates the rigid laser beam quad and hit indicator dot from [`LaserVisual`].
    pub fn update_laser(&self, visual: &LaserVisual) -> VrResult<()> {
        self.update_laser_with_beam(visual, true)
    }

    /// Updates the laser overlays, optionally suppressing the beam quad (`show_beam = false`).
    pub fn update_laser_with_beam(&self, visual: &LaserVisual, show_beam: bool) -> VrResult<()> {
        let mut cache = self.laser_vis.get();
        let result = unsafe {
            crate::overlay::laser_visibility::apply_laser_visual_cached_opts(
                self.ctx.overlay_fn(),
                self.laser_handle(),
                self.laser_dot_handle(),
                visual,
                show_beam,
                &mut cache,
            )
        };
        self.laser_vis.set(cache);
        result
    }
}
