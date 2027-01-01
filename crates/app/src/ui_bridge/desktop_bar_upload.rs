use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, MAX_DESKTOP_WINDOWS, OverlayId, WindowId,
};
use platform_win::D3dContext;
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer};
use vr_openvr::OverlayManager;

use super::UiBridge;

impl UiBridge {
    /// Renders `window_id`'s desktop bar and uploads only the dirty `D3D11_BOX` region to OpenVR.
    ///
    /// Lazily allocates the per-window `640x480` D3D11 BGRA8 texture on first use.
    pub fn render_and_upload_desktop_bar(
        &mut self,
        window_id: WindowId,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        snap: &DesktopBarRenderSnapshot,
    ) {
        let wid = usize::from(window_id);
        if wid >= MAX_DESKTOP_WINDOWS {
            return;
        }
        let created = self.desktop_bar_textures[wid].is_none();
        if created {
            match d3d.create_bgra8_texture(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT, None) {
                Ok(tex) => {
                    self.desktop_bar_textures[wid] = Some(tex);
                    if let Some(renderer) = self.desktop_bar_renderers[wid].as_mut() {
                        renderer.invalidate();
                    }
                }
                Err(err) => {
                    log::error!(
                        "[overlay] create_bgra8_texture(DesktopBar({window_id})) failed: {err}"
                    );
                    return;
                }
            }
        }
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            desktop_bar_renderers,
            desktop_bar_textures,
            desktop_bar_delayed_releases,
            defer_gpu_submit,
            pending_submit_mask,
            last_frame_index,
            ..
        } = self;
        let renderer = desktop_bar_renderers[wid].get_or_insert_with(DesktopBarRenderer::new);
        let out = renderer.render(snap, active_palette, fonts);
        if out.dirty.is_empty() {
            return;
        }
        let Some(tex) = desktop_bar_textures[wid].as_ref() else {
            return;
        };
        let mask = if created {
            if let Some(bit) = super::ui_submit_bit(OverlayId::DesktopBar(window_id)) {
                *pending_submit_mask &= !bit;
            }
            None
        } else {
            defer_gpu_submit.then_some(pending_submit_mask)
        };
        let ok = Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::DesktopBar(window_id),
            tex,
            out,
            mask,
        );
        if created && !ok {
            if let Err(err) = overlays.clear_texture(OverlayId::DesktopBar(window_id)) {
                log::warn!("[overlay] clear_texture(DesktopBar({window_id})) failed: {err}");
            }
            if let Some(failed_tex) = desktop_bar_textures[wid].take() {
                desktop_bar_delayed_releases.push(*last_frame_index, failed_tex);
            }
            renderer.invalidate();
        }
    }
}
