use super::{UiBridge, subregion_row_pitch};
use crate::desktop_bar_ui::{DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarRenderer};
use domain::{OverlayId, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH};
use platform_win::{D3dContext, PlatformResult};
use vr_openvr::OverlayManager;

impl UiBridge {
    /// Creates and submits initial keyboard, wrist, and desktop bar textures.
    ///
    /// Skips already-live textures so partial-failure rebuild retries never drop a submitted
    /// texture while OpenVR still references it.
    pub fn init_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        bar: &DesktopBarRenderer,
    ) -> PlatformResult<()> {
        self.init_keyboard_texture(d3d, overlays)?;
        if self.wrist_texture.is_none() {
            let wrist_tex = d3d.create_bgra8_texture(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT, None)?;
            self.wrist_renderer.invalidate();
            let _ = Self::submit_texture(overlays, OverlayId::Wrist, &wrist_tex);
            self.wrist_texture = Some(wrist_tex);
        }
        if self.desktop_bar_texture.is_none() {
            let bar_tex = d3d.create_bgra8_texture(
                DESKTOP_BAR_TEX_WIDTH,
                DESKTOP_BAR_TEX_HEIGHT,
                Some(bar.bgra_bytes()),
            )?;
            let _ = Self::submit_texture(overlays, OverlayId::DesktopBar, &bar_tex);
            self.desktop_bar_texture = Some(bar_tex);
        }
        Ok(())
    }

    /// Releases all owned UI textures (and deferred release queue) before recreating the D3D11 device.
    pub fn release_textures(&mut self) {
        self.keyboard_texture = None;
        self.keyboard_tex_dims = (0, 0);
        self.keyboard_delayed_releases.drain_all();
        self.wrist_texture = None;
        self.desktop_bar_texture = None;
    }

    /// Returns `true` when any UI texture was released and needs rebuilding.
    #[must_use]
    pub fn needs_rebuild(&self) -> bool {
        self.keyboard_texture.is_none()
            || self.wrist_texture.is_none()
            || self.desktop_bar_texture.is_none()
    }

    /// Recreates keyboard, wrist, and desktop bar textures on the current device.
    pub fn rebuild_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        bar: &DesktopBarRenderer,
    ) -> PlatformResult<()> {
        self.init_textures(d3d, overlays, bar)
    }

    /// Uploads the full legacy desktop control bar buffer.
    pub fn upload_desktop_bar_full(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        bytes: &[u8],
    ) {
        let Some(tex) = self.desktop_bar_texture.as_ref() else {
            return;
        };
        Self::upload_region(
            d3d,
            overlays,
            OverlayId::DesktopBar,
            tex,
            (0, 0, DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT),
            subregion_row_pitch(DESKTOP_BAR_TEX_WIDTH),
            bytes,
        );
    }
}
