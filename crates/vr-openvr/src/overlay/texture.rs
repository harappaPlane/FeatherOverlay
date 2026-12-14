use std::ffi::c_void;

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{
    COLOR_SPACE_AUTO, TEXTURE_TYPE_DIRECTX, Texture_t, VR_IVROverlay_FnTable,
    VR_OVERLAY_ERROR_NONE, VROverlayHandle_t, VRTextureBounds_t,
};

/// Returns full D3D11 UV bounds (`u: 0..1`, `v: 0..1`, top-left origin, no vertical flip).
#[must_use]
pub const fn full_d3d11_bounds() -> VRTextureBounds_t {
    VRTextureBounds_t {
        uMin: 0.0,
        vMin: 0.0,
        uMax: 1.0,
        vMax: 1.0,
    }
}

/// Builds an OpenVR `Texture_t` descriptor for a Direct3D 11 `ID3D11Texture2D` pointer.
#[must_use]
pub const fn make_d3d11_texture(raw_ptr: *mut c_void) -> Texture_t {
    Texture_t {
        handle: raw_ptr,
        eType: TEXTURE_TYPE_DIRECTX,
        eColorSpace: COLOR_SPACE_AUTO,
    }
}

/// Sets the UV texture bounds on an overlay.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn set_overlay_texture_bounds(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    bounds: &VRTextureBounds_t,
) -> VrResult<()> {
    // SAFETY: Guaranteed by caller.
    let ovr = unsafe { &*overlay_fn };
    let f = ovr
        .SetOverlayTextureBounds
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::SetOverlayTextureBounds",
            code: -1,
        })?;
    // SAFETY: `bounds` is a valid pointer to `VRTextureBounds_t`.
    let err = unsafe { f(handle, bounds) };
    if err != VR_OVERLAY_ERROR_NONE {
        return Err(VrError::OverlayError {
            op: "SetOverlayTextureBounds",
            code: err,
        });
    }
    Ok(())
}

/// Submits a D3D11 texture pointer to an OpenVR overlay, optionally updating UV bounds first.
///
/// # Safety
/// `overlay_fn` must point to a valid `VR_IVROverlay_FnTable`, and `raw_ptr` must be a
/// live `ID3D11Texture2D*` kept alive until OpenVR finishes displaying it.
pub unsafe fn submit_d3d11_texture(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    raw_ptr: *mut c_void,
    bounds: Option<VRTextureBounds_t>,
) -> VrResult<()> {
    if raw_ptr.is_null() {
        return Err(VrError::InvalidArgument("D3D11 texture pointer is null"));
    }
    if let Some(b) = bounds {
        // SAFETY: Caller guarantees `overlay_fn` is valid.
        unsafe { set_overlay_texture_bounds(overlay_fn, handle, &b)? };
    }
    // SAFETY: Caller guarantees `overlay_fn` is valid.
    let ovr = unsafe { &*overlay_fn };
    let f = ovr.SetOverlayTexture.ok_or(VrError::InterfaceUnavailable {
        name: "IVROverlay::SetOverlayTexture",
        code: -1,
    })?;
    let tex = make_d3d11_texture(raw_ptr);
    // SAFETY: `tex` points to a valid `ID3D11Texture2D*`.
    let err = unsafe { f(handle, &tex) };
    if err != VR_OVERLAY_ERROR_NONE {
        return Err(VrError::OverlayError {
            op: "SetOverlayTexture",
            code: err,
        });
    }
    Ok(())
}

/// Clears the texture bound to an overlay (safe before releasing GPU resources on resize).
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn clear_overlay_texture(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
) -> VrResult<()> {
    // SAFETY: Guaranteed by caller.
    let ovr = unsafe { &*overlay_fn };
    let f = ovr
        .ClearOverlayTexture
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVROverlay::ClearOverlayTexture",
            code: -1,
        })?;
    // SAFETY: Valid overlay handle and function pointer.
    let err = unsafe { f(handle) };
    if err != VR_OVERLAY_ERROR_NONE {
        return Err(VrError::OverlayError {
            op: "ClearOverlayTexture",
            code: err,
        });
    }
    Ok(())
}

/// Uploads an RGBA8 pixel buffer to an overlay via `IVROverlay::SetOverlayRaw`.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn set_overlay_raw_rgba(
    overlay_fn: *const VR_IVROverlay_FnTable,
    handle: VROverlayHandle_t,
    rgba: &mut [u8],
    width: u32,
    height: u32,
) -> VrResult<()> {
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4));
    if width == 0 || height == 0 || expected_len != Some(rgba.len()) {
        return Err(VrError::InvalidArgument("invalid RGBA buffer dimensions"));
    }
    // SAFETY: Guaranteed by caller.
    let ovr = unsafe { &*overlay_fn };
    let f = ovr.SetOverlayRaw.ok_or(VrError::InterfaceUnavailable {
        name: "IVROverlay::SetOverlayRaw",
        code: -1,
    })?;
    // SAFETY: `rgba` is a valid mutable buffer of `width * height * 4` bytes.
    let err = unsafe { f(handle, rgba.as_mut_ptr().cast::<c_void>(), width, height, 4) };
    if err != VR_OVERLAY_ERROR_NONE {
        return Err(VrError::OverlayError {
            op: "SetOverlayRaw",
            code: err,
        });
    }
    Ok(())
}
