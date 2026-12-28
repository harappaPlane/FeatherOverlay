use domain::OverlayId;
use platform_win::D3dContext;
use ui_renderer::RenderOutput;
use vr_openvr::OverlayManager;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use super::{UiBridge, rgba_pm_to_bgra_region};

impl UiBridge {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_output(
        scratch_bgra: &mut [u8],
        d3d: &D3dContext,
        overlays: &OverlayManager,
        id: OverlayId,
        tex: &ID3D11Texture2D,
        out: RenderOutput<'_>,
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
        )
    }

    pub(super) fn upload_region(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        id: OverlayId,
        tex: &ID3D11Texture2D,
        rect: (u32, u32, u32, u32),
        pitch: u32,
        data: &[u8],
    ) -> bool {
        let (x, y, width, height) = rect;
        match d3d.update_texture_region(tex, x, y, width, height, pitch, data) {
            Ok(()) => {
                d3d.flush();
                Self::submit_texture(overlays, id, tex)
            }
            Err(err) => {
                log::error!("[overlay] update_texture_region({id:?}) failed: {err}");
                false
            }
        }
    }
}
