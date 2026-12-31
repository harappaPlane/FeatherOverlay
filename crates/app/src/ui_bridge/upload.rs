use domain::{MAX_DESKTOP_WINDOWS, OverlayId};
use platform_win::D3dContext;
use ui_renderer::RenderOutput;
use vr_openvr::OverlayManager;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use super::UiBridge;
use super::bgra_region::rgba_pm_to_bgra_region;

/// Fixed deterministic submission order for all 14 CPU-rendered UI overlays.
pub(super) const UI_SUBMIT_ORDER: [OverlayId; 14] = [
    OverlayId::Keyboard,
    OverlayId::Wrist,
    OverlayId::WristMedia,
    OverlayId::WristBattery,
    OverlayId::WristToast,
    OverlayId::DesktopBar(0),
    OverlayId::DesktopBar(1),
    OverlayId::DesktopBar(2),
    OverlayId::DesktopBar(3),
    OverlayId::DesktopBar(4),
    OverlayId::DesktopBar(5),
    OverlayId::DesktopBar(6),
    OverlayId::DesktopBar(7),
    OverlayId::Settings,
];

/// Returns the unique single-bit mask identifying a UI overlay inside a batched GPU submit.
#[must_use]
pub const fn ui_submit_bit(id: OverlayId) -> Option<u32> {
    let shift = match id {
        OverlayId::Keyboard => 0,
        OverlayId::Wrist => 1,
        OverlayId::WristMedia => 2,
        OverlayId::WristBattery => 3,
        OverlayId::WristToast => 4,
        OverlayId::DesktopBar(wid) if (wid as usize) < MAX_DESKTOP_WINDOWS => 5 + wid as u32,
        OverlayId::Settings => 13,
        _ => return None,
    };
    Some(1u32 << shift)
}

impl UiBridge {
    /// Begins deferring UI `d3d.flush()` and `SetOverlayTexture` calls until [`Self::finish_upload_batch`].
    pub fn begin_upload_batch(&mut self) {
        self.defer_gpu_submit = true;
        self.pending_submit_mask = 0;
    }

    /// Returns the bitmask of UI overlays awaiting end-of-tick flush and OpenVR submission.
    #[must_use]
    pub const fn pending_submit_mask(&self) -> u32 {
        self.pending_submit_mask
    }

    /// Clears a single overlay's pending deferred-submit bit (e.g. on release or immediate upload).
    pub(super) fn clear_pending_submit(&mut self, id: OverlayId) {
        if let Some(bit) = ui_submit_bit(id) {
            self.pending_submit_mask &= !bit;
        }
    }

    /// Issues a single `d3d.flush()` and deduplicated `SetOverlayTexture` calls for all dirty UI overlays.
    pub fn finish_upload_batch(&mut self, d3d: &D3dContext, overlays: &OverlayManager) -> usize {
        self.defer_gpu_submit = false;
        let mask = std::mem::replace(&mut self.pending_submit_mask, 0);
        if mask == 0 {
            return 0;
        }
        d3d.flush();
        let mut submitted = 0usize;
        let mut settings_submit_failed = false;
        for id in UI_SUBMIT_ORDER {
            if let Some(bit) = ui_submit_bit(id)
                && (mask & bit) != 0
                && let Some(tex) = self.texture_for_overlay(id)
            {
                let ok = Self::submit_texture(overlays, id, tex);
                if !ok && id == OverlayId::Settings {
                    settings_submit_failed = true;
                }
                submitted += 1;
            }
        }
        if settings_submit_failed {
            self.mark_settings_upload_failed();
        }
        submitted
    }

    fn texture_for_overlay(&self, id: OverlayId) -> Option<&ID3D11Texture2D> {
        match id {
            OverlayId::Keyboard => self.keyboard_texture.as_ref(),
            OverlayId::Wrist => self.wrist_texture.as_ref(),
            OverlayId::WristMedia => self.wrist_media_texture.as_ref(),
            OverlayId::WristBattery => self.wrist_battery_texture.as_ref(),
            OverlayId::WristToast => self.wrist_toast_texture.as_ref(),
            OverlayId::DesktopBar(wid) => self
                .desktop_bar_textures
                .get(usize::from(wid))
                .and_then(Option::as_ref),
            OverlayId::Settings => self.settings_texture.as_ref(),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_output(
        scratch_bgra: &mut [u8],
        d3d: &D3dContext,
        overlays: &OverlayManager,
        id: OverlayId,
        tex: &ID3D11Texture2D,
        out: RenderOutput<'_>,
        pending_submit_mask: Option<&mut u32>,
    ) -> bool {
        let Some((x, y, width, height, pitch)) = rgba_pm_to_bgra_region(
            out.pixels_rgba_pm,
            out.width,
            out.height,
            out.dirty,
            scratch_bgra,
        ) else {
            if !out.dirty.is_empty() {
                log::error!(
                    "[overlay] upload_render_output({id:?}) skipped: conversion failed for dirty region {:?} (surface {}x{})",
                    out.dirty,
                    out.width,
                    out.height
                );
            }
            return false;
        };
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4)
            .min(scratch_bgra.len());
        Self::upload_region(
            d3d,
            overlays,
            id,
            tex,
            (x, y, width, height),
            pitch,
            &scratch_bgra[..len],
            pending_submit_mask,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_region(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        id: OverlayId,
        tex: &ID3D11Texture2D,
        rect: (u32, u32, u32, u32),
        pitch: u32,
        data: &[u8],
        pending_submit_mask: Option<&mut u32>,
    ) -> bool {
        let (x, y, width, height) = rect;
        match d3d.update_texture_region(tex, x, y, width, height, pitch, data) {
            Ok(()) => {
                if let Some(mask) = pending_submit_mask {
                    if let Some(bit) = ui_submit_bit(id) {
                        *mask |= bit;
                    }
                    true
                } else {
                    d3d.flush();
                    Self::submit_texture(overlays, id, tex)
                }
            }
            Err(err) => {
                log::error!("[overlay] update_texture_region({id:?}) failed: {err}");
                false
            }
        }
    }
}
