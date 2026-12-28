use std::ffi::CStr;

use domain::DeviceRole;
use glam::Affine3A;

use crate::error::{VrError, VrResult};
use crate::input::pose::affine_to_hmd_matrix34;
use crate::openvr_capi::{
    INVALID_OVERLAY_HANDLE, K_UN_TRACKED_DEVICE_INDEX_HMD, K_UN_TRACKED_DEVICE_INDEX_INVALID,
    TRACKED_CONTROLLER_ROLE_LEFT_HAND, TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
    TRACKING_UNIVERSE_STANDING, TrackedDeviceIndex_t, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
    VR_OVERLAY_ERROR_NONE, VROverlayHandle_t,
};
use crate::overlay::texture::{full_d3d11_bounds, set_overlay_texture_bounds};

pub(crate) fn check_err(op: &'static str, code: i32) -> VrResult<()> {
    if code == VR_OVERLAY_ERROR_NONE {
        Ok(())
    } else {
        Err(VrError::OverlayError { op, code })
    }
}

pub(crate) unsafe fn create_flat_overlay(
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
    if let Err(err) = unsafe { set_overlay_texture_bounds(overlay_fn, handle, &bounds) } {
        unsafe { destroy_if_valid(overlay_fn, handle) };
        return Err(err);
    }
    Ok(handle)
}

pub(crate) unsafe fn destroy_if_valid(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
) {
    if handle != INVALID_OVERLAY_HANDLE
        && let Some(destroy_fn) = unsafe { &*overlay_fn }.DestroyOverlay
        && let Err(err) = check_err("DestroyOverlay", unsafe { destroy_fn(handle) })
    {
        log::warn!("[overlay] DestroyOverlay failed: {err}");
    }
}

pub(crate) unsafe fn set_visible(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    visible: bool,
) -> VrResult<()> {
    let ovr = unsafe { &*overlay_fn };
    let (f, op) = if visible {
        (ovr.ShowOverlay, "ShowOverlay")
    } else {
        (ovr.HideOverlay, "HideOverlay")
    };
    let func = f.ok_or(VrError::InterfaceUnavailable { name: op, code: -1 })?;
    check_err(op, unsafe { func(handle) })
}

pub(crate) unsafe fn set_width(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    width_meters: f32,
) -> VrResult<()> {
    if !width_meters.is_finite() || width_meters <= 0.0 {
        return Err(VrError::InvalidArgument("overlay width must be positive"));
    }
    let ovr = unsafe { &*overlay_fn };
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

pub(crate) unsafe fn set_alpha(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    alpha: f32,
) -> VrResult<()> {
    if !alpha.is_finite() {
        return Err(VrError::InvalidArgument("overlay alpha must be finite"));
    }
    let ovr = unsafe { &*overlay_fn };
    let f = ovr.SetOverlayAlpha.ok_or(VrError::InterfaceUnavailable {
        name: "IVROverlay::SetOverlayAlpha",
        code: -1,
    })?;
    check_err("SetOverlayAlpha", unsafe {
        f(handle, alpha.clamp(0.0, 1.0))
    })
}

pub(crate) unsafe fn set_sort_order(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    sort_order: u32,
) -> VrResult<()> {
    let ovr = unsafe { &*overlay_fn };
    let f = ovr
        .SetOverlaySortOrder
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::SetOverlaySortOrder",
            code: -1,
        })?;
    check_err("SetOverlaySortOrder", unsafe { f(handle, sort_order) })
}

pub(crate) unsafe fn set_flag(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    flag: u32,
    enabled: bool,
) -> VrResult<()> {
    let ovr = unsafe { &*overlay_fn };
    let f = ovr.SetOverlayFlag.ok_or(VrError::InterfaceUnavailable {
        name: "IVROverlay::SetOverlayFlag",
        code: -1,
    })?;
    check_err("SetOverlayFlag", unsafe { f(handle, flag, enabled) })
}

pub(crate) unsafe fn set_transform_absolute(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    transform: Affine3A,
) -> VrResult<()> {
    let ovr = unsafe { &*overlay_fn };
    let f = ovr
        .SetOverlayTransformAbsolute
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::SetOverlayTransformAbsolute",
            code: -1,
        })?;
    let mat = affine_to_hmd_matrix34(transform);
    check_err("SetOverlayTransformAbsolute", unsafe {
        f(handle, TRACKING_UNIVERSE_STANDING, &mat)
    })
}

pub(crate) unsafe fn set_transform_tracked_device(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    device_index: TrackedDeviceIndex_t,
    transform: Affine3A,
) -> VrResult<()> {
    let ovr = unsafe { &*overlay_fn };
    let f = ovr
        .SetOverlayTransformTrackedDeviceRelative
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::SetOverlayTransformTrackedDeviceRelative",
            code: -1,
        })?;
    let mat = affine_to_hmd_matrix34(transform);
    check_err("SetOverlayTransformTrackedDeviceRelative", unsafe {
        f(handle, device_index, &mat)
    })
}

pub(crate) unsafe fn resolve_device_index(
    system_fn: *const VR_IVRSystem_FnTable,
    role: DeviceRole,
) -> Option<TrackedDeviceIndex_t> {
    match role {
        DeviceRole::Hmd => Some(K_UN_TRACKED_DEVICE_INDEX_HMD),
        DeviceRole::LeftController | DeviceRole::RightController => {
            let sys = unsafe { &*system_fn };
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
