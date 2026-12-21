use super::{UiBridge, subregion_byte_offset, subregion_row_pitch};
use crate::desktop_bar_ui::{DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarRenderer};
use crate::wrist_ui::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer};
use domain::OverlayId;
use platform_win::{D3dContext, PlatformResult};
use vr_openvr::{KEYBOARD_TEX_HEIGHT, KEYBOARD_TEX_WIDTH, KeyboardRenderer, OverlayManager};

impl UiBridge {
    /// Creates and submits initial legacy keyboard, wrist, and desktop bar textures.
    pub fn init_legacy_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        kb: &KeyboardRenderer,
        wrist: &WristUiRenderer,
        bar: &DesktopBarRenderer,
    ) -> PlatformResult<()> {
        let kb_tex = d3d.create_bgra8_texture(
            KEYBOARD_TEX_WIDTH,
            KEYBOARD_TEX_HEIGHT,
            Some(kb.bgra_bytes()),
        )?;
        let wrist_tex =
            d3d.create_bgra8_texture(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT, Some(wrist.bgra_bytes()))?;
        let bar_tex = d3d.create_bgra8_texture(
            DESKTOP_BAR_TEX_WIDTH,
            DESKTOP_BAR_TEX_HEIGHT,
            Some(bar.bgra_bytes()),
        )?;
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

    /// Recreates legacy keyboard, wrist, and desktop bar textures on the current device.
    pub fn rebuild_legacy_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        kb: &KeyboardRenderer,
        wrist: &WristUiRenderer,
        bar: &DesktopBarRenderer,
    ) -> PlatformResult<()> {
        self.init_legacy_textures(d3d, overlays, kb, wrist, bar)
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

    /// Uploads the full legacy wrist UI buffer.
    pub fn upload_wrist_full(&mut self, d3d: &D3dContext, overlays: &OverlayManager, bytes: &[u8]) {
        let Some(tex) = self.wrist_texture.as_ref() else {
            return;
        };
        Self::upload_region(
            d3d,
            overlays,
            OverlayId::Wrist,
            tex,
            (0, 0, WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT),
            subregion_row_pitch(WRIST_TEX_WIDTH),
            bytes,
        );
    }

    /// Uploads a legacy wrist UI sub-region.
    pub fn upload_wrist_rect(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        bytes: &[u8],
        rect: (u32, u32, u32, u32),
    ) {
        let Some(tex) = self.wrist_texture.as_ref() else {
            return;
        };
        let (x, y, width, height) = rect;
        let offset = subregion_byte_offset(x, y, WRIST_TEX_WIDTH);
        let Some(data) = bytes.get(offset..) else {
            eprintln!("[overlay] upload_wrist_rect offset {offset} out of bounds");
            return;
        };
        Self::upload_region(
            d3d,
            overlays,
            OverlayId::Wrist,
            tex,
            (x, y, width, height),
            subregion_row_pitch(WRIST_TEX_WIDTH),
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
