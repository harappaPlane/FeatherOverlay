use domain::{
    OverlayId, WRIST_BATTERY_TEX_HEIGHT, WRIST_BATTERY_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT,
    WRIST_MEDIA_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
};
use platform_win::{D3dContext, PlatformResult};
use vr_openvr::OverlayManager;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use super::UiBridge;

fn ensure_satellite_texture(
    d3d: &D3dContext,
    overlays: &OverlayManager,
    slot: &mut Option<ID3D11Texture2D>,
    id: OverlayId,
    dims: (u32, u32),
) -> PlatformResult<bool> {
    if slot.is_some() {
        return Ok(false);
    }
    let (width, height) = dims;
    let tex = d3d.create_bgra8_texture(width, height, None)?;
    UiBridge::submit_texture(overlays, id, &tex);
    *slot = Some(tex);
    Ok(true)
}

impl UiBridge {
    /// Creates and submits the three wrist satellite (`BGRA8`) textures if missing.
    pub(super) fn init_satellite_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        let Self {
            wrist_media_renderer,
            wrist_battery_renderer,
            wrist_toast_renderer,
            wrist_media_texture,
            wrist_battery_texture,
            wrist_toast_texture,
            ..
        } = self;
        if ensure_satellite_texture(
            d3d,
            overlays,
            wrist_media_texture,
            OverlayId::WristMedia,
            (WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT),
        )? {
            wrist_media_renderer.invalidate();
        }
        if ensure_satellite_texture(
            d3d,
            overlays,
            wrist_battery_texture,
            OverlayId::WristBattery,
            (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT),
        )? {
            wrist_battery_renderer.invalidate();
        }
        if ensure_satellite_texture(
            d3d,
            overlays,
            wrist_toast_texture,
            OverlayId::WristToast,
            (WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT),
        )? {
            wrist_toast_renderer.invalidate();
        }
        Ok(())
    }

    /// Releases all three wrist satellite textures and invalidates their renderers.
    pub(super) fn release_satellite_textures(&mut self) {
        self.wrist_media_texture = None;
        self.wrist_battery_texture = None;
        self.wrist_toast_texture = None;
        self.wrist_media_renderer.invalidate();
        self.wrist_battery_renderer.invalidate();
        self.wrist_toast_renderer.invalidate();
        self.clear_pending_submit(OverlayId::WristMedia);
        self.clear_pending_submit(OverlayId::WristBattery);
        self.clear_pending_submit(OverlayId::WristToast);
    }

    /// Returns `true` when any wrist satellite texture needs rebuilding.
    #[must_use]
    pub(super) fn satellites_need_rebuild(&self) -> bool {
        self.wrist_media_texture.is_none()
            || self.wrist_battery_texture.is_none()
            || self.wrist_toast_texture.is_none()
    }
}
