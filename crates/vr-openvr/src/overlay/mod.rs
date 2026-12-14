pub mod laser;
pub mod texture;

use std::ffi::{CStr, c_void};

use domain::{DeviceRole, LaserVisual, OverlayId};
use glam::Affine3A;

use crate::context::VrContext;
use crate::error::{VrError, VrResult};
use crate::input::pose::affine_to_hmd_matrix34;
use crate::openvr_capi::{
    INVALID_OVERLAY_HANDLE, K_UN_TRACKED_DEVICE_INDEX_HMD, K_UN_TRACKED_DEVICE_INDEX_INVALID,
    TRACKED_CONTROLLER_ROLE_LEFT_HAND, TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
    TRACKING_UNIVERSE_STANDING, TrackedDeviceIndex_t, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
    VR_OVERLAY_ERROR_NONE, VROverlayHandle_t,
};
use crate::overlay::laser::{LASER_QUAD_WIDTH_METERS, apply_laser_visual};
use crate::overlay::texture::{
    clear_overlay_texture, full_d3d11_bounds, set_overlay_texture_bounds, submit_d3d11_texture,
};

const OVERLAY_SPECS: [(&CStr, &CStr); 4] = [
    (c"vr_overlay.desktop", c"VR Overlay Desktop"),
    (c"vr_overlay.keyboard", c"VR Overlay Keyboard"),
    (c"vr_overlay.wrist", c"VR Overlay Wrist"),
    (c"vr_overlay.laser", c"VR Overlay Laser"),
];

/// Manages the lifecycle, transforms, visibility, and textures of flat OpenVR overlays.
///
/// Strictly flat planes in MVP (never configures curvature).
pub struct OverlayManager {
    overlay_fn: *const VR_IVROverlay_FnTable,
    system_fn: *const VR_IVRSystem_FnTable,
    handles: [VROverlayHandle_t; 4],
}

impl OverlayManager {
    /// Creates all Phase 1 MVP overlays (Desktop, Keyboard, Wrist, Laser) in hidden state.
    pub fn new(ctx: &VrContext) -> VrResult<Self> {
        let overlay_fn = ctx.overlay_fn();
        let mut handles = [INVALID_OVERLAY_HANDLE; 4];
        for (i, (key, name)) in OVERLAY_SPECS.iter().enumerate() {
            match create_flat_overlay(overlay_fn, key, name) {
                Ok(h) => handles[i] = h,
                Err(e) => {
                    for &h in &handles[..i] {
                        destroy_if_valid(overlay_fn, h);
                    }
                    return Err(e);
                }
            }
        }
        let mgr = Self {
            overlay_fn,
            system_fn: ctx.system_fn(),
            handles,
        };
        mgr.set_width_raw(mgr.laser_handle(), LASER_QUAD_WIDTH_METERS)?;
        Ok(mgr)
    }

    /// Returns the OpenVR handle for a logical [`OverlayId`].
    #[must_use]
    pub const fn handle(&self, id: OverlayId) -> VROverlayHandle_t {
        match id {
            OverlayId::Desktop => self.handles[0],
            OverlayId::Keyboard => self.handles[1],
            OverlayId::Wrist => self.handles[2],
        }
    }

    /// Returns the OpenVR handle for the laser beam overlay.
    #[must_use]
    pub const fn laser_handle(&self) -> VROverlayHandle_t {
        self.handles[3]
    }

    /// Shows or hides an overlay.
    pub fn set_visible(&self, id: OverlayId, visible: bool) -> VrResult<()> {
        let ovr = unsafe { &*self.overlay_fn };
        let (f, op) = if visible {
            (ovr.ShowOverlay, "ShowOverlay")
        } else {
            (ovr.HideOverlay, "HideOverlay")
        };
        let func = f.ok_or(VrError::InterfaceUnavailable { name: op, code: -1 })?;
        check_err(op, unsafe { func(self.handle(id)) })
    }

    /// Sets an overlay's physical width in meters (flat aspect-preserving quad).
    pub fn set_width_meters(&self, id: OverlayId, width_meters: f32) -> VrResult<()> {
        self.set_width_raw(self.handle(id), width_meters)
    }

    /// Sets an overlay's alpha opacity (`0.0..=1.0`).
    pub fn set_alpha(&self, id: OverlayId, alpha: f32) -> VrResult<()> {
        if !alpha.is_finite() {
            return Err(VrError::InvalidArgument("overlay alpha must be finite"));
        }
        let ovr = unsafe { &*self.overlay_fn };
        let f = ovr.SetOverlayAlpha.ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::SetOverlayAlpha",
            code: -1,
        })?;
        check_err("SetOverlayAlpha", unsafe {
            f(self.handle(id), alpha.clamp(0.0, 1.0))
        })
    }

    /// Sets an overlay's world-space standing transform.
    pub fn set_transform_absolute(&self, id: OverlayId, transform: Affine3A) -> VrResult<()> {
        let ovr = unsafe { &*self.overlay_fn };
        let f = ovr
            .SetOverlayTransformAbsolute
            .ok_or(VrError::InterfaceUnavailable {
                name: "IVROverlay::SetOverlayTransformAbsolute",
                code: -1,
            })?;
        let mat = affine_to_hmd_matrix34(transform);
        check_err("SetOverlayTransformAbsolute", unsafe {
            f(self.handle(id), TRACKING_UNIVERSE_STANDING, &mat)
        })
    }

    /// Attaches an overlay relative to a specific OpenVR tracked device index.
    pub fn set_transform_tracked_device(
        &self,
        id: OverlayId,
        device_index: TrackedDeviceIndex_t,
        transform: Affine3A,
    ) -> VrResult<()> {
        let ovr = unsafe { &*self.overlay_fn };
        let f =
            ovr.SetOverlayTransformTrackedDeviceRelative
                .ok_or(VrError::InterfaceUnavailable {
                    name: "IVROverlay::SetOverlayTransformTrackedDeviceRelative",
                    code: -1,
                })?;
        let mat = affine_to_hmd_matrix34(transform);
        check_err("SetOverlayTransformTrackedDeviceRelative", unsafe {
            f(self.handle(id), device_index, &mat)
        })
    }

    /// Attaches an overlay relative to a logical [`DeviceRole`].
    pub fn set_transform_for_role(
        &self,
        id: OverlayId,
        role: DeviceRole,
        transform: Affine3A,
    ) -> VrResult<()> {
        let idx = self
            .resolve_device_index(role)
            .ok_or(VrError::InvalidArgument("tracked device role unavailable"))?;
        self.set_transform_tracked_device(id, idx, transform)
    }

    /// Submits a D3D11 texture pointer to the target overlay.
    ///
    /// # Safety
    /// `raw_ptr` must be a valid `ID3D11Texture2D*` kept alive until OpenVR releases it.
    pub unsafe fn submit_d3d11_texture(&self, id: OverlayId, raw_ptr: *mut c_void) -> VrResult<()> {
        unsafe { submit_d3d11_texture(self.overlay_fn, self.handle(id), raw_ptr, None) }
    }

    /// Clears the bound texture on an overlay (use before releasing resized GPU textures).
    pub fn clear_texture(&self, id: OverlayId) -> VrResult<()> {
        unsafe { clear_overlay_texture(self.overlay_fn, self.handle(id)) }
    }

    /// Updates the rigid laser beam quad pose and UV crop from [`LaserVisual`].
    pub fn update_laser(&self, visual: &LaserVisual) -> VrResult<()> {
        unsafe { apply_laser_visual(self.overlay_fn, self.laser_handle(), visual) }
    }

    fn set_width_raw(&self, handle: VROverlayHandle_t, width_meters: f32) -> VrResult<()> {
        if !width_meters.is_finite() || width_meters <= 0.0 {
            return Err(VrError::InvalidArgument("overlay width must be positive"));
        }
        let ovr = unsafe { &*self.overlay_fn };
        let f = ovr
            .SetOverlayWidthInMeters
            .ok_or(VrError::InterfaceUnavailable {
                name: "IVROverlay::SetOverlayWidthInMeters",
                code: -1,
            })?;
        check_err("SetOverlayWidthInMeters", unsafe {
            f(handle, width_meters)
        })
    }

    fn resolve_device_index(&self, role: DeviceRole) -> Option<TrackedDeviceIndex_t> {
        match role {
            DeviceRole::Hmd => Some(K_UN_TRACKED_DEVICE_INDEX_HMD),
            DeviceRole::LeftController | DeviceRole::RightController => {
                let sys = unsafe { &*self.system_fn };
                let f = sys.GetTrackedDeviceIndexForControllerRole?;
                let vr_role = match role {
                    DeviceRole::LeftController => TRACKED_CONTROLLER_ROLE_LEFT_HAND,
                    _ => TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
                };
                let idx = unsafe { f(vr_role) };
                (idx != K_UN_TRACKED_DEVICE_INDEX_INVALID).then_some(idx)
            }
            DeviceRole::Tracker(_) => None,
        }
    }
}

impl Drop for OverlayManager {
    fn drop(&mut self) {
        for &h in self.handles.iter().rev() {
            destroy_if_valid(self.overlay_fn, h);
        }
    }
}

fn create_flat_overlay(
    overlay_fn: *const VR_IVROverlay_FnTable,
    key: &CStr,
    name: &CStr,
) -> VrResult<VROverlayHandle_t> {
    let ovr = unsafe { &*overlay_fn };
    let create_fn = ovr.CreateOverlay.ok_or(VrError::InterfaceUnavailable {
        name: "IVROverlay::CreateOverlay",
        code: -1,
    })?;
    let mut handle = INVALID_OVERLAY_HANDLE;
    check_err("CreateOverlay", unsafe {
        create_fn(key.as_ptr(), name.as_ptr(), &mut handle)
    })?;
    let bounds = full_d3d11_bounds();
    unsafe { set_overlay_texture_bounds(overlay_fn, handle, &bounds)? };
    Ok(handle)
}

fn destroy_if_valid(overlay_fn: *const VR_IVROverlay_FnTable, handle: VROverlayHandle_t) {
    if handle != INVALID_OVERLAY_HANDLE
        && let Some(destroy_fn) = unsafe { &*overlay_fn }.DestroyOverlay
    {
        let _ = unsafe { destroy_fn(handle) };
    }
}

fn check_err(op: &'static str, code: i32) -> VrResult<()> {
    if code == VR_OVERLAY_ERROR_NONE {
        Ok(())
    } else {
        Err(VrError::OverlayError { op, code })
    }
}
