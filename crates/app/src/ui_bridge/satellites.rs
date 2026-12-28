use domain::{
    OverlayId, WRIST_BATTERY_TEX_HEIGHT, WRIST_BATTERY_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT,
    WRIST_MEDIA_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
};
use platform_win::{D3dContext, PlatformResult};
use ui_renderer::{WristBatteryRenderSnapshot, WristMediaRenderSnapshot, WristToastRenderSnapshot};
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
    let _ = UiBridge::submit_texture(overlays, id, &tex);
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

    /// Renders the media satellite and uploads any dirty sub-region to `WristMedia`.
    pub fn render_and_upload_wrist_media(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        snap: &WristMediaRenderSnapshot<'_>,
    ) {
        if self.wrist_media_texture.is_none() {
            return;
        }
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            wrist_media_renderer,
            wrist_media_texture,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let Some(tex) = wrist_media_texture.as_ref() else {
            return;
        };
        let out = wrist_media_renderer.render(snap, active_palette, fonts);
        if out.dirty.is_empty() {
            return;
        }
        let mask = defer_gpu_submit.then_some(pending_submit_mask);
        Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::WristMedia,
            tex,
            out,
            mask,
        );
    }

    /// Renders the battery satellite and uploads any dirty sub-region to `WristBattery`.
    pub fn render_and_upload_wrist_battery(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        snap: &WristBatteryRenderSnapshot,
    ) {
        if self.wrist_battery_texture.is_none() {
            return;
        }
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            wrist_battery_renderer,
            wrist_battery_texture,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let Some(tex) = wrist_battery_texture.as_ref() else {
            return;
        };
        let out = wrist_battery_renderer.render(snap, active_palette, fonts);
        if out.dirty.is_empty() {
            return;
        }
        let mask = defer_gpu_submit.then_some(pending_submit_mask);
        Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::WristBattery,
            tex,
            out,
            mask,
        );
    }

    /// Renders the toast satellite and uploads any dirty sub-region to `WristToast`.
    pub fn render_and_upload_wrist_toast(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        snap: &WristToastRenderSnapshot,
    ) {
        if self.wrist_toast_texture.is_none() {
            return;
        }
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            wrist_toast_renderer,
            wrist_toast_texture,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let Some(tex) = wrist_toast_texture.as_ref() else {
            return;
        };
        let out = wrist_toast_renderer.render(snap, active_palette, fonts);
        if out.dirty.is_empty() {
            return;
        }
        let mask = defer_gpu_submit.then_some(pending_submit_mask);
        Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::WristToast,
            tex,
            out,
            mask,
        );
    }
}
