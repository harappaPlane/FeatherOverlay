pub mod laser;
mod laser_tex;
mod laser_visibility;
mod lifecycle;
mod raw;
pub mod texture;

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Arc;

use domain::{DeviceRole, LaserVisual, OverlayId};
use glam::Affine3A;

use crate::context::VrContext;
use crate::error::{VrError, VrResult};
use crate::openvr_capi::{TrackedDeviceIndex_t, VROverlayHandle_t};
use crate::overlay::laser::LaserVisibilityCache;
use crate::overlay::texture::{clear_overlay_texture, submit_d3d11_texture};

/// Manages the lifecycle, transforms, visibility, and textures of flat OpenVR overlays.
///
/// Holds an [`Arc<VrContext>`] so [`OverlayManager::drop`] always destroys all overlays
/// before [`VrContext::drop`] invokes `VR_ShutdownInternal` and unloads `openvr_api.dll`.
/// Strictly flat planes in MVP (never configures curvature).
pub struct OverlayManager {
    ctx: Arc<VrContext>,
    handles: [VROverlayHandle_t; 6],
    laser_vis: Cell<LaserVisibilityCache>,
}

impl OverlayManager {
    /// Returns the OpenVR handle for a logical [`OverlayId`].
    #[must_use]
    pub const fn handle(&self, id: OverlayId) -> VROverlayHandle_t {
        match id {
            OverlayId::Desktop => self.handles[0],
            OverlayId::DesktopBar => self.handles[1],
            OverlayId::Keyboard => self.handles[2],
            OverlayId::Wrist => self.handles[3],
        }
    }

    /// Returns the OpenVR handle for the laser beam overlay.
    #[must_use]
    pub const fn laser_handle(&self) -> VROverlayHandle_t {
        self.handles[4]
    }

    /// Returns the OpenVR handle for the laser hit-point indicator dot overlay.
    #[must_use]
    pub const fn laser_dot_handle(&self) -> VROverlayHandle_t {
        self.handles[5]
    }

    /// Shows or hides an overlay.
    pub fn set_visible(&self, id: OverlayId, visible: bool) -> VrResult<()> {
        unsafe { raw::set_visible(self.ctx.overlay_fn(), self.handle(id), visible) }
    }

    /// Sets an overlay's physical width in meters (flat aspect-preserving quad).
    pub fn set_width_meters(&self, id: OverlayId, width_meters: f32) -> VrResult<()> {
        unsafe { raw::set_width(self.ctx.overlay_fn(), self.handle(id), width_meters) }
    }

    /// Sets an overlay's alpha opacity (`0.0..=1.0`).
    pub fn set_alpha(&self, id: OverlayId, alpha: f32) -> VrResult<()> {
        unsafe { raw::set_alpha(self.ctx.overlay_fn(), self.handle(id), alpha) }
    }

    /// Sets an overlay's world-space standing transform.
    pub fn set_transform_absolute(&self, id: OverlayId, transform: Affine3A) -> VrResult<()> {
        unsafe { raw::set_transform_absolute(self.ctx.overlay_fn(), self.handle(id), transform) }
    }

    /// Attaches an overlay relative to a specific OpenVR tracked device index.
    pub fn set_transform_tracked_device(
        &self,
        id: OverlayId,
        device_index: TrackedDeviceIndex_t,
        transform: Affine3A,
    ) -> VrResult<()> {
        unsafe {
            raw::set_transform_tracked_device(
                self.ctx.overlay_fn(),
                self.handle(id),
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
        let idx = unsafe { raw::resolve_device_index(self.ctx.system_fn(), role) }
            .ok_or(VrError::InvalidArgument("tracked device role unavailable"))?;
        self.set_transform_tracked_device(id, idx, transform)
    }

    /// Submits a D3D11 texture pointer to the target overlay.
    ///
    /// # Safety
    /// `raw_ptr` must be a valid `ID3D11Texture2D*` kept alive until OpenVR releases it.
    pub unsafe fn submit_d3d11_texture(&self, id: OverlayId, raw_ptr: *mut c_void) -> VrResult<()> {
        unsafe { submit_d3d11_texture(self.ctx.overlay_fn(), self.handle(id), raw_ptr, None) }
    }

    /// Clears the bound texture on an overlay (use before releasing resized GPU textures).
    pub fn clear_texture(&self, id: OverlayId) -> VrResult<()> {
        unsafe { clear_overlay_texture(self.ctx.overlay_fn(), self.handle(id)) }
    }

    /// Clears bound textures on Desktop, DesktopBar, Keyboard, and Wrist overlays for safe shutdown or reset.
    pub fn clear_all_textures(&self) -> VrResult<()> {
        let mut first_err = None;
        for id in [
            OverlayId::Desktop,
            OverlayId::DesktopBar,
            OverlayId::Keyboard,
            OverlayId::Wrist,
        ] {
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
