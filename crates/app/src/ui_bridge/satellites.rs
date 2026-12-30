use domain::OverlayId;
use platform_win::D3dContext;
use ui_renderer::{WristBatteryRenderSnapshot, WristMediaRenderSnapshot, WristToastRenderSnapshot};
use vr_openvr::OverlayManager;

use super::UiBridge;

impl UiBridge {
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
        snap: &WristToastRenderSnapshot<'_>,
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
