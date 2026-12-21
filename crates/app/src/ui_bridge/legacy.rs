use super::{UiBridge, subregion_byte_offset, subregion_row_pitch};
use crate::desktop_bar_ui::{DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarRenderer};
use domain::{OverlayId, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH};
use platform_win::{D3dContext, PlatformResult};
use vr_openvr::{KEYBOARD_TEX_HEIGHT, KEYBOARD_TEX_WIDTH, KeyboardRenderer, OverlayManager};

impl UiBridge {
    /// Creates and submits initial keyboard, wrist, and desktop bar textures.
    pub fn init_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        kb: &KeyboardRenderer,
        bar: &DesktopBarRenderer,
    ) -> PlatformResult<()> {
        let kb_tex = d3d.create_bgra8_texture(
            KEYBOARD_TEX_WIDTH,
            KEYBOARD_TEX_HEIGHT,
            Some(kb.bgra_bytes()),
        )?;
        let wrist_tex = d3d.create_bgra8_texture(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT, None)?;
        let bar_tex = d3d.create_bgra8_texture(
            DESKTOP_BAR_TEX_WIDTH,
            DESKTOP_BAR_TEX_HEIGHT,
            Some(bar.bgra_bytes()),
        )?;
        self.wrist_renderer.invalidate();
        Self::submit_texture(overlays, OverlayId::Keyboard, &kb_tex);
        Self::submit_texture(overlays, OverlayId::Wrist, &wrist_tex);
        Self::submit_texture(overlays, OverlayId::DesktopBar, &bar_tex);
        self.keyboard_texture = Some(kb_tex);
        self.wrist_texture = Some(wrist_tex);
        self.desktop_bar_texture = Some(bar_tex);
        Ok(())
    }

    /// Releases all owned UI textures before recreating the D3D11 device.
    pub fn release_textures(&mut self) {
        self.keyboard_texture = None;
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
        kb: &KeyboardRenderer,
        bar: &DesktopBarRenderer,
    ) -> PlatformResult<()> {
        self.init_textures(d3d, overlays, kb, bar)
    }

    /// Uploads a dirty keyboard sub-region from the legacy keyboard renderer.
    pub fn upload_keyboard_rect(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        renderer: &KeyboardRenderer,
        dirty: vr_openvr::DirtyRect,
    ) {
        let Some(tex) = self.keyboard_texture.as_ref() else {
            return;
        };
        let bytes = renderer.bgra_bytes();
        let offset = subregion_byte_offset(dirty.x, dirty.y, KEYBOARD_TEX_WIDTH);
        let Some(data) = bytes.get(offset..) else {
            eprintln!("[overlay] upload_keyboard_rect offset {offset} out of bounds");
            return;
        };
        Self::upload_region(
            d3d,
            overlays,
            OverlayId::Keyboard,
            tex,
            (dirty.x, dirty.y, dirty.width, dirty.height),
            subregion_row_pitch(KEYBOARD_TEX_WIDTH),
            data,
        );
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
