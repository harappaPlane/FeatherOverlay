use std::ffi::c_void;

use domain::Rgba8;
use platform_win::{D3dContext, PlatformError, PlatformResult};
use vr_openvr::OverlayManager;
use vr_openvr::overlay::laser::{
    LASER_DOT_TEX_SIZE, LASER_TEX_HEIGHT, LASER_TEX_WIDTH, generate_laser_beam_bgra_colored,
    generate_laser_dot_bgra_colored,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use super::UiBridge;

const BEAM_DIMS: (u32, u32) = (LASER_TEX_WIDTH, LASER_TEX_HEIGHT);
const DOT_DIMS: (u32, u32) = (LASER_DOT_TEX_SIZE, LASER_DOT_TEX_SIZE);

impl UiBridge {
    /// Ensures laser beam/dot D3D11 textures exist and submits them to OpenVR.
    pub(super) fn init_laser_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        let color = self.active_palette.laser;
        if self.laser_beam_texture.is_some()
            && self.laser_dot_texture.is_some()
            && self.applied_laser_color == Some(color)
        {
            return Ok(());
        }
        let beam_bgra = generate_laser_beam_bgra_colored(LASER_TEX_WIDTH, LASER_TEX_HEIGHT, color);
        let dot_bgra = generate_laser_dot_bgra_colored(LASER_DOT_TEX_SIZE, color);
        let update_existing = self.applied_laser_color != Some(color);
        if update_existing {
            self.applied_laser_color = None;
        }
        Self::ensure_laser_texture(
            d3d,
            &mut self.laser_beam_texture,
            BEAM_DIMS,
            &beam_bgra,
            update_existing,
        )?;
        Self::ensure_laser_texture(
            d3d,
            &mut self.laser_dot_texture,
            DOT_DIMS,
            &dot_bgra,
            update_existing,
        )?;
        let Some((beam_ptr, dot_ptr)) = self.laser_raw_ptrs() else {
            return Err(PlatformError::InvalidArgument("laser textures missing"));
        };
        d3d.flush();
        // SAFETY: Both texture pointers remain live in `self` while OpenVR references them.
        if let Err(err) = unsafe { overlays.submit_laser_d3d11_textures(beam_ptr, dot_ptr) } {
            log::warn!("[overlay] submit_laser_d3d11_textures failed: {err}");
            self.applied_laser_color = None;
            return Ok(());
        }
        self.applied_laser_color = Some(color);
        Ok(())
    }

    /// Regenerates laser beam/dot BGRA8 pixels, uploads them, and resubmits both hands.
    ///
    /// Returns `true` on success or when the requested color is already applied.
    pub fn update_laser_color(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        color: Rgba8,
    ) -> bool {
        if self.applied_laser_color == Some(color)
            && self.laser_beam_texture.is_some()
            && self.laser_dot_texture.is_some()
        {
            return true;
        }
        let beam_bgra = generate_laser_beam_bgra_colored(LASER_TEX_WIDTH, LASER_TEX_HEIGHT, color);
        let dot_bgra = generate_laser_dot_bgra_colored(LASER_DOT_TEX_SIZE, color);
        if let Err(err) =
            Self::update_laser_texture(d3d, &mut self.laser_beam_texture, BEAM_DIMS, &beam_bgra)
        {
            log::error!("[overlay] update_laser_color beam D3D11 update failed: {err}");
            self.applied_laser_color = None;
            return false;
        }
        if let Err(err) =
            Self::update_laser_texture(d3d, &mut self.laser_dot_texture, DOT_DIMS, &dot_bgra)
        {
            log::error!("[overlay] update_laser_color dot D3D11 update failed: {err}");
            self.applied_laser_color = None;
            return false;
        }
        let Some((beam_ptr, dot_ptr)) = self.laser_raw_ptrs() else {
            log::error!("[overlay] update_laser_color missing laser textures");
            self.applied_laser_color = None;
            return false;
        };
        d3d.flush();
        // SAFETY: Both texture pointers remain live in `self` while OpenVR references them.
        if let Err(err) = unsafe { overlays.submit_laser_d3d11_textures(beam_ptr, dot_ptr) } {
            log::warn!("[overlay] update_laser_color failed: {err}");
            self.applied_laser_color = None;
            return false;
        }
        self.applied_laser_color = Some(color);
        true
    }

    fn ensure_laser_texture(
        d3d: &D3dContext,
        slot: &mut Option<ID3D11Texture2D>,
        dims: (u32, u32),
        bgra: &[u8],
        update_existing: bool,
    ) -> PlatformResult<()> {
        let (w, h) = dims;
        match slot {
            Some(tex) if update_existing => {
                d3d.update_texture_region(tex, 0, 0, w, h, w * 4, bgra)?;
            }
            Some(_) => {}
            None => {
                *slot = Some(d3d.create_bgra8_texture(w, h, Some(bgra))?);
            }
        }
        Ok(())
    }

    fn update_laser_texture(
        d3d: &D3dContext,
        slot: &mut Option<ID3D11Texture2D>,
        dims: (u32, u32),
        bgra: &[u8],
    ) -> PlatformResult<()> {
        let (w, h) = dims;
        if let Some(tex) = slot.as_ref() {
            d3d.update_texture_region(tex, 0, 0, w, h, w * 4, bgra)
        } else {
            *slot = Some(d3d.create_bgra8_texture(w, h, Some(bgra))?);
            Ok(())
        }
    }

    /// Marks the laser texture upload as failed so `laser_needs_retry` triggers a retry.
    pub fn mark_laser_upload_failed(&mut self) {
        self.applied_laser_color = None;
    }

    /// Returns `true` when laser textures are missing or the active laser color is not yet applied.
    #[must_use]
    pub fn laser_needs_retry(&self) -> bool {
        self.laser_needs_rebuild() || self.applied_laser_color != Some(self.active_palette.laser)
    }

    /// Releases all laser textures so they are recreated on the current D3D11 device.
    pub(super) fn release_laser_textures(&mut self) {
        self.laser_beam_texture = None;
        self.laser_dot_texture = None;
        self.applied_laser_color = None;
    }

    /// Returns `true` when either laser texture slot is missing.
    #[must_use]
    pub(super) fn laser_needs_rebuild(&self) -> bool {
        self.laser_beam_texture.is_none() || self.laser_dot_texture.is_none()
    }

    /// Returns `true` when both laser beam and dot D3D11 textures are currently allocated.
    #[must_use]
    pub fn has_laser_textures(&self) -> bool {
        self.laser_beam_texture.is_some() && self.laser_dot_texture.is_some()
    }

    /// Returns the laser color currently uploaded to OpenVR, if any.
    #[must_use]
    pub const fn applied_laser_color(&self) -> Option<Rgba8> {
        self.applied_laser_color
    }

    fn laser_raw_ptrs(&self) -> Option<(*mut c_void, *mut c_void)> {
        let beam = self.laser_beam_texture.as_ref()?;
        let dot = self.laser_dot_texture.as_ref()?;
        Some((
            D3dContext::texture_raw_ptr(beam),
            D3dContext::texture_raw_ptr(dot),
        ))
    }
}
