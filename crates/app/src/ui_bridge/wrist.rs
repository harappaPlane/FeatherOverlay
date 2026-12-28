use domain::OverlayId;
use platform_win::D3dContext;
use ui_renderer::{RenderOutput, WristRenderSnapshot};
use vr_openvr::OverlayManager;

use super::UiBridge;

impl UiBridge {
    /// Renders the wrist watch UI on the CPU and returns premultiplied RGBA8 output.
    pub fn render_wrist_output(&mut self, snap: &WristRenderSnapshot) -> RenderOutput<'_> {
        let palette = self.active_palette;
        self.wrist_renderer.render(snap, &palette, &mut self.fonts)
    }

    /// Renders the wrist watch UI and uploads any dirty sub-region to the D3D11 texture.
    pub fn render_and_upload_wrist(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        snap: &WristRenderSnapshot,
    ) {
        if self.wrist_texture.is_none() {
            return;
        }
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            wrist_renderer,
            wrist_texture,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let Some(tex) = wrist_texture.as_ref() else {
            return;
        };
        let out = wrist_renderer.render(snap, active_palette, fonts);
        if out.dirty.is_empty() {
            return;
        }
        let mask = defer_gpu_submit.then_some(pending_submit_mask);
        Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::Wrist,
            tex,
            out,
            mask,
        );
    }
}
