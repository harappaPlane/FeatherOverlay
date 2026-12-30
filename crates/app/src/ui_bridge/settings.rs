use domain::{OverlayId, SETTINGS_TEX_HEIGHT, SETTINGS_TEX_WIDTH, ThemePalette};
use platform_win::D3dContext;
use ui_renderer::{RenderOutput, SettingsSnapshot};
use vr_openvr::OverlayManager;

use super::UiBridge;

impl UiBridge {
    /// Renders the settings panel on the CPU using the active palette.
    pub fn render_settings_output(&mut self, snap: &SettingsSnapshot<'_>) -> RenderOutput<'_> {
        let palette = self.active_palette;
        self.settings_renderer
            .render(snap, &palette, &mut self.fonts)
    }

    /// Renders the settings panel with `preview_palette` and uploads the dirty region.
    ///
    /// Returns `true` when the texture exists and the render was cached or uploaded,
    /// and `false` when texture creation or the initial upload failed.
    pub fn render_and_upload_settings(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        snap: &SettingsSnapshot<'_>,
        preview_palette: ThemePalette,
    ) -> bool {
        let created = self.settings_texture.is_none();
        if created {
            match d3d.create_bgra8_texture(SETTINGS_TEX_WIDTH, SETTINGS_TEX_HEIGHT, None) {
                Ok(tex) => {
                    self.settings_texture = Some(tex);
                    self.settings_renderer.invalidate();
                }
                Err(err) => {
                    log::error!("[overlay] create_bgra8_texture(Settings) failed: {err}");
                    self.settings_texture = None;
                    self.settings_renderer.invalidate();
                    self.clear_pending_submit(OverlayId::Settings);
                    return false;
                }
            }
        }
        let Self {
            scratch_bgra,
            fonts,
            settings_renderer,
            settings_texture,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let out = settings_renderer.render(snap, &preview_palette, fonts);
        if out.dirty.is_empty() {
            return true;
        }
        let Some(tex) = settings_texture.as_ref() else {
            return false;
        };
        let mask = if created {
            if let Some(bit) = super::ui_submit_bit(OverlayId::Settings) {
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
            OverlayId::Settings,
            tex,
            out,
            mask,
        );
        if created && !ok {
            if let Err(err) = overlays.clear_texture(OverlayId::Settings) {
                log::warn!("[overlay] clear_texture(Settings) failed: {err}");
            }
            settings_texture.take();
            settings_renderer.invalidate();
            return false;
        }
        ok
    }

    /// Returns `true` when the settings panel D3D11 texture is currently allocated.
    #[must_use]
    pub fn has_settings_texture(&self) -> bool {
        self.settings_texture.is_some()
    }

    /// Releases the settings D3D11 texture and clears its deferred submit state.
    pub(super) fn release_settings_texture(&mut self) {
        self.settings_texture = None;
        self.settings_renderer.invalidate();
        self.clear_pending_submit(OverlayId::Settings);
    }

    /// Forces the next settings render to repaint the full panel.
    pub fn invalidate_settings(&mut self) {
        self.settings_renderer.invalidate();
    }
}
