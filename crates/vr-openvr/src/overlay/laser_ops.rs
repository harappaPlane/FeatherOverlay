use std::ffi::c_void;

use domain::{Hand, LaserVisual};

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{VR_IVROverlay_FnTable, VROverlayHandle_t};
use crate::overlay::texture::{clear_overlay_texture, submit_d3d11_texture};
use crate::overlay::{
    LASER_DOT_SLOT_INDEX, LASER_LEFT_DOT_SLOT_INDEX, LASER_LEFT_SLOT_INDEX,
    LASER_RIGHT_DOT_SLOT_INDEX, LASER_RIGHT_SLOT_INDEX, LASER_SLOT_INDEX, OverlayManager,
};

const fn hand_slot(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

/// Submits D3D11 beam and dot textures to an overlay handle pair without changing UV bounds.
/// Attempts both handles even if the first fails and returns the first error.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`, and both raw pointers
/// must be live `ID3D11Texture2D*` values kept alive until OpenVR releases them.
pub unsafe fn submit_laser_d3d11_textures(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
    beam_raw_ptr: *mut c_void,
    dot_raw_ptr: *mut c_void,
) -> VrResult<()> {
    if beam_raw_ptr.is_null() || dot_raw_ptr.is_null() {
        return Err(VrError::InvalidArgument(
            "laser D3D11 texture pointer is null",
        ));
    }
    let mut first_err = None;
    // SAFETY: Caller guarantees `overlay_fn` is valid and both pointers are non-null textures.
    unsafe {
        for (handle, raw_ptr) in [
            (laser_handle, beam_raw_ptr),
            (laser_dot_handle, dot_raw_ptr),
        ] {
            if let Err(err) = submit_d3d11_texture(overlay_fn, handle, raw_ptr, None)
                && first_err.is_none()
            {
                first_err = Some(err);
            }
        }
    }
    match first_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// Clears bound textures on both the laser beam and hit-dot overlays, attempting both handles
/// even if the first fails and returning the first error.
///
/// # Safety
/// `overlay_fn` must point to a valid initialized `VR_IVROverlay_FnTable`.
pub unsafe fn clear_laser_textures(
    overlay_fn: *const VR_IVROverlay_FnTable,
    laser_handle: VROverlayHandle_t,
    laser_dot_handle: VROverlayHandle_t,
) -> VrResult<()> {
    let mut first_err = None;
    for handle in [laser_handle, laser_dot_handle] {
        // SAFETY: Caller guarantees `overlay_fn` is valid.
        if let Err(err) = unsafe { clear_overlay_texture(overlay_fn, handle) }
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

impl OverlayManager {
    /// Returns the OpenVR handle for the laser beam overlay of `hand`.
    #[must_use]
    pub const fn laser_handle_for_hand(&self, hand: Hand) -> VROverlayHandle_t {
        match hand {
            Hand::Left => self.handles[LASER_LEFT_SLOT_INDEX],
            Hand::Right => self.handles[LASER_RIGHT_SLOT_INDEX],
        }
    }

    /// Returns the OpenVR handle for the laser hit-point indicator dot overlay of `hand`.
    #[must_use]
    pub const fn laser_dot_handle_for_hand(&self, hand: Hand) -> VROverlayHandle_t {
        match hand {
            Hand::Left => self.handles[LASER_LEFT_DOT_SLOT_INDEX],
            Hand::Right => self.handles[LASER_RIGHT_DOT_SLOT_INDEX],
        }
    }

    /// Returns the OpenVR handle for the left-hand laser beam overlay.
    #[must_use]
    pub const fn laser_handle(&self) -> VROverlayHandle_t {
        self.handles[LASER_SLOT_INDEX]
    }

    /// Returns the OpenVR handle for the left-hand laser hit-point indicator dot overlay.
    #[must_use]
    pub const fn laser_dot_handle(&self) -> VROverlayHandle_t {
        self.handles[LASER_DOT_SLOT_INDEX]
    }

    /// Submits the beam and hit-dot D3D11 textures to both hands' laser overlays.
    ///
    /// # Safety
    /// Both raw pointers must be valid `ID3D11Texture2D*` values kept alive until release.
    pub unsafe fn submit_laser_d3d11_textures(
        &self,
        beam_raw_ptr: *mut c_void,
        dot_raw_ptr: *mut c_void,
    ) -> VrResult<()> {
        let mut first_err = None;
        for hand in [Hand::Left, Hand::Right] {
            // SAFETY: Caller guarantees the pointers are valid and textures remain alive.
            if let Err(err) = unsafe {
                submit_laser_d3d11_textures(
                    self.ctx.overlay_fn(),
                    self.laser_handle_for_hand(hand),
                    self.laser_dot_handle_for_hand(hand),
                    beam_raw_ptr,
                    dot_raw_ptr,
                )
            } && first_err.is_none()
            {
                first_err = Some(err);
            }
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    /// Clears all four laser overlay textures (left/right beam and hit-dot overlays).
    pub fn clear_laser_textures(&self) -> VrResult<()> {
        let mut first_err = None;
        for hand in [Hand::Left, Hand::Right] {
            // SAFETY: `self.ctx` is alive for the lifetime of `self`.
            if let Err(err) = unsafe {
                clear_laser_textures(
                    self.ctx.overlay_fn(),
                    self.laser_handle_for_hand(hand),
                    self.laser_dot_handle_for_hand(hand),
                )
            } && first_err.is_none()
            {
                first_err = Some(err);
            }
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    /// Updates the left-hand rigid laser beam quad and hit indicator dot from [`LaserVisual`].
    pub fn update_laser(&self, visual: &LaserVisual) -> VrResult<()> {
        self.update_laser_with_beam(visual, true)
    }

    /// Updates the left-hand laser overlays, optionally suppressing the beam quad (`show_beam = false`).
    pub fn update_laser_with_beam(&self, visual: &LaserVisual, show_beam: bool) -> VrResult<()> {
        self.update_laser_for_hand(Hand::Left, visual, show_beam)
    }

    /// Updates `hand`'s rigid laser beam quad and hit indicator dot from [`LaserVisual`].
    pub fn update_laser_for_hand(
        &self,
        hand: Hand,
        visual: &LaserVisual,
        show_beam: bool,
    ) -> VrResult<()> {
        let slot = hand_slot(hand);
        let mut cache = self.laser_vis[slot].get();
        let result = unsafe {
            crate::overlay::laser_visibility::apply_laser_visual_cached_opts(
                self.ctx.overlay_fn(),
                self.laser_handle_for_hand(hand),
                self.laser_dot_handle_for_hand(hand),
                visual,
                show_beam,
                &mut cache,
            )
        };
        self.laser_vis[slot].set(cache);
        result
    }
}
