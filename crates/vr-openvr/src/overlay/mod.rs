pub mod laser;
mod laser_ops;
mod laser_tex;
mod laser_visibility;
mod lifecycle;
mod raw;
pub mod texture;

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Arc;

use domain::{DeviceRole, OverlayId};
use glam::Affine3A;

use crate::context::VrContext;
use crate::error::{VrError, VrResult};
use crate::openvr_capi::{INVALID_OVERLAY_HANDLE, TrackedDeviceIndex_t, VROverlayHandle_t};
use crate::overlay::laser::LaserVisibilityCache;
use crate::overlay::texture::{clear_overlay_texture, submit_d3d11_texture};

pub use lifecycle::{
    CONTENT_OVERLAY_COUNT, LASER_DOT_SLOT_INDEX, LASER_LEFT_DOT_SLOT_INDEX, LASER_LEFT_SLOT_INDEX,
    LASER_RIGHT_DOT_SLOT_INDEX, LASER_RIGHT_SLOT_INDEX, LASER_SLOT_INDEX, OVERLAY_SLOT_COUNT,
    content_overlay_ids, is_premultiplied_overlay, overlay_slot_index,
};

/// Manages the lifecycle, transforms, visibility, and textures of up to 26 flat OpenVR overlays.
///
/// Holds an [`Arc<VrContext>`] so [`OverlayManager::drop`] always destroys all overlays
/// before [`VrContext::drop`] invokes `VR_ShutdownInternal` and unloads `openvr_api.dll`.
/// Strictly flat planes in MVP (never configures curvature).
pub struct OverlayManager {
    ctx: Arc<VrContext>,
    handles: [VROverlayHandle_t; OVERLAY_SLOT_COUNT],
    laser_vis: [Cell<LaserVisibilityCache>; 2],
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

    /// Clears bound textures on all 26 overlays (22 content: `Desktop(0..8)`, `DesktopBar(0..8)`,
    /// `Keyboard`, `Wrist`, `WristMedia`, `WristBattery`, `WristToast`, `Settings`, plus 4 laser:
    /// left/right beam and hit-dot) for safe shutdown or reset.
    pub fn clear_all_textures(&self) -> VrResult<()> {
        let mut first_err = None;
        for id in content_overlay_ids() {
            if let Err(err) = self.clear_texture(id)
                && first_err.is_none()
            {
                first_err = Some(err);
            }
        }
        if let Err(err) = self.clear_laser_textures()
            && first_err.is_none()
        {
            first_err = Some(err);
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}
