use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, MAX_DESKTOP_WINDOWS, OverlayId,
    WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WindowId,
};
use platform_win::{D3dContext, PlatformResult};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, RenderOutput};
use vr_openvr::OverlayManager;

use super::UiBridge;

impl UiBridge {
    /// Creates and submits initial keyboard and wrist textures.
    ///
    /// Desktop bar textures (`640x480`) are lazily allocated per window when first drawn so
    /// 0-window startup keeps GPU UI allocation minimal.
    pub fn init_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        self.init_keyboard_texture(d3d, overlays)?;
        if self.wrist_texture.is_none() {
            let wrist_tex = d3d.create_bgra8_texture(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT, None)?;
            self.wrist_renderer.invalidate();
            Self::submit_texture(overlays, OverlayId::Wrist, &wrist_tex);
            self.wrist_texture = Some(wrist_tex);
        }
        self.init_satellite_textures(d3d, overlays)?;
        Ok(())
    }

    /// Releases all owned UI textures (and deferred release queues) before recreating the D3D11 device.
    pub fn release_textures(&mut self) {
        self.keyboard_texture = None;
        self.keyboard_tex_dims = (0, 0);
        self.keyboard_delayed_releases.drain_all();
        self.wrist_texture = None;
        self.release_settings_texture();
        for slot in &mut self.desktop_bar_textures {
            *slot = None;
        }
        self.desktop_bar_delayed_releases.drain_all();
        self.invalidate_all_desktop_bars();
        self.release_satellite_textures();
        self.defer_gpu_submit = false;
        self.pending_submit_mask = 0;
    }

    /// Returns `true` when core UI textures (keyboard, wrist, or satellites) need rebuilding.
    #[must_use]
    pub fn needs_rebuild(&self) -> bool {
        self.keyboard_texture.is_none()
            || self.wrist_texture.is_none()
            || self.satellites_need_rebuild()
    }

    /// Recreates core UI textures on the current device.
    pub fn rebuild_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        self.init_textures(d3d, overlays)
    }

    /// Returns the number of currently live desktop bar D3D11 textures.
    #[must_use]
    pub fn desktop_bar_texture_count(&self) -> usize {
        self.desktop_bar_textures
            .iter()
            .filter(|t| t.is_some())
            .count()
    }

    /// Returns `true` when a desktop bar D3D11 texture is currently allocated for `window_id`.
    #[must_use]
    pub fn has_desktop_bar_texture(&self, window_id: WindowId) -> bool {
        self.desktop_bar_textures
            .get(usize::from(window_id))
            .is_some_and(Option::is_some)
    }

    /// Returns the number of retired desktop bar textures awaiting 3-frame deferred release.
    #[must_use]
    pub fn delayed_desktop_bar_release_len(&self) -> usize {
        self.desktop_bar_delayed_releases.len()
    }

    /// Invalidates all allocated desktop bar renderers so their next render uploads full `640x480`.
    pub fn invalidate_all_desktop_bars(&mut self) {
        for renderer in self.desktop_bar_renderers.iter_mut().flatten() {
            renderer.invalidate();
        }
    }

    /// Retires the desktop bar D3D11 texture for `window_id` into the 3-frame deferred release queue.
    ///
    /// Callers must call `overlays.clear_texture(OverlayId::DesktopBar(window_id))` before this
    /// method to prevent compositor GPU UAF.
    pub fn release_desktop_bar_texture(&mut self, window_id: WindowId) {
        let wid = usize::from(window_id);
        if wid >= MAX_DESKTOP_WINDOWS {
            return;
        }
        if let Some(old_tex) = self.desktop_bar_textures[wid].take() {
            self.desktop_bar_delayed_releases
                .push(self.last_frame_index, old_tex);
        }
        if let Some(renderer) = self.desktop_bar_renderers[wid].as_mut() {
            renderer.invalidate();
        }
        self.clear_pending_submit(OverlayId::DesktopBar(window_id));
    }

    /// Renders a window's desktop bar on the CPU (lazily creating its renderer) and returns
    /// premultiplied RGBA8 output with its dirty rect.
    ///
    /// Returns `None` when `window_id >= MAX_DESKTOP_WINDOWS`.
    pub fn render_desktop_bar_output(
        &mut self,
        window_id: WindowId,
        snap: &DesktopBarRenderSnapshot,
    ) -> Option<RenderOutput<'_>> {
        let wid = usize::from(window_id);
        if wid >= MAX_DESKTOP_WINDOWS {
            return None;
        }
        let palette = self.active_palette;
        let renderer = self.desktop_bar_renderers[wid].get_or_insert_with(DesktopBarRenderer::new);
        Some(renderer.render(snap, &palette, &mut self.fonts))
    }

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
