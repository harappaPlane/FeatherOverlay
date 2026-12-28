use domain::{KeyVisualState, KeyboardLayoutKind, KeyboardSize, OverlayId};
use platform_win::{D3dContext, DelayedReleaseQueue, PlatformError, PlatformResult};
use vr_openvr::OverlayManager;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use super::UiBridge;

fn detach_keyboard_texture_deferred(
    overlays: &OverlayManager,
    keyboard_texture: &mut Option<ID3D11Texture2D>,
    keyboard_tex_dims: &mut (u32, u32),
    keyboard_delayed_releases: &mut DelayedReleaseQueue<ID3D11Texture2D>,
    frame_index: u64,
) {
    if let Err(err) = overlays.clear_texture(OverlayId::Keyboard) {
        log::warn!("[overlay] clear_texture(Keyboard) failed: {err}");
    }
    if let Some(old_tex) = keyboard_texture.take() {
        keyboard_delayed_releases.push(frame_index, old_tex);
    }
    *keyboard_tex_dims = (0, 0);
}

impl UiBridge {
    /// Returns the dimensions `(width, height)` of the currently allocated keyboard D3D11 texture.
    #[must_use]
    pub const fn keyboard_tex_dims(&self) -> (u32, u32) {
        self.keyboard_tex_dims
    }

    /// Returns the number of retired keyboard textures awaiting 3-frame deferred release.
    #[must_use]
    pub fn delayed_keyboard_release_len(&self) -> usize {
        self.keyboard_delayed_releases.len()
    }

    /// Allocates, renders, uploads, and submits the initial keyboard D3D11 BGRA8 texture.
    ///
    /// Skips re-creation if a texture matching the active renderer dimensions is already live
    /// (preventing immediate Drop of a submitted texture during partial-failure rebuild retries).
    pub(super) fn init_keyboard_texture(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        let expected_dims = self.keyboard_renderer.dimensions();
        if self.keyboard_texture.is_some() && self.keyboard_tex_dims == expected_dims {
            return Ok(());
        }
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            keyboard_renderer,
            keyboard_tex_dims,
            keyboard_texture,
            keyboard_delayed_releases,
            ..
        } = self;
        if keyboard_texture.is_some() {
            detach_keyboard_texture_deferred(
                overlays,
                keyboard_texture,
                keyboard_tex_dims,
                keyboard_delayed_releases,
                0,
            );
        }
        let out = keyboard_renderer.render_full(active_palette, fonts);
        let (w, h) = (out.width, out.height);
        let kb_tex = d3d.create_bgra8_texture(w, h, None)?;
        if !Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::Keyboard,
            &kb_tex,
            out,
            None,
        ) {
            if let Err(err) = overlays.clear_texture(OverlayId::Keyboard) {
                log::warn!("[overlay] clear_texture(Keyboard) failed: {err}");
            }
            return Err(PlatformError::InvalidArgument(
                "keyboard initial upload/submit failed",
            ));
        }
        *keyboard_texture = Some(kb_tex);
        *keyboard_tex_dims = (w, h);
        Ok(())
    }

    /// Redraws a single keycap differentially (`±2px`) and uploads it to the keyboard texture.
    pub fn redraw_keyboard_key(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        key_idx: u8,
        state: KeyVisualState,
    ) {
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            keyboard_renderer,
            keyboard_tex_dims,
            keyboard_texture,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let Some(out) = keyboard_renderer.redraw_key(key_idx, state, active_palette, fonts) else {
            return;
        };
        if *keyboard_tex_dims != (out.width, out.height) {
            return;
        }
        let Some(tex) = keyboard_texture.as_ref() else {
            return;
        };
        let mask = defer_gpu_submit.then_some(pending_submit_mask);
        let _ = Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::Keyboard,
            tex,
            out,
            mask,
        );
    }

    /// Switches keyboard layout/size, recreating the D3D11 texture with 3-frame delayed release on resize.
    pub fn set_keyboard_layout(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        kind: KeyboardLayoutKind,
        size: KeyboardSize,
        frame_index: u64,
    ) {
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            keyboard_renderer,
            keyboard_tex_dims,
            keyboard_texture,
            keyboard_delayed_releases,
            defer_gpu_submit,
            pending_submit_mask,
            ..
        } = self;
        let out = keyboard_renderer.set_layout(kind, size, active_palette, fonts);
        let new_dims = (out.width, out.height);
        if *keyboard_tex_dims != new_dims || keyboard_texture.is_none() {
            if let Some(bit) = super::ui_submit_bit(OverlayId::Keyboard) {
                *pending_submit_mask &= !bit;
            }
            let uploaded = match d3d.create_bgra8_texture(new_dims.0, new_dims.1, None) {
                Ok(new_tex) => {
                    let ok = Self::upload_output(
                        scratch_bgra,
                        d3d,
                        overlays,
                        OverlayId::Keyboard,
                        &new_tex,
                        out,
                        None,
                    );
                    if ok {
                        if let Some(old_tex) = keyboard_texture.replace(new_tex) {
                            keyboard_delayed_releases.push(frame_index, old_tex);
                        }
                        *keyboard_tex_dims = new_dims;
                    }
                    ok
                }
                Err(err) => {
                    log::error!("[overlay] create Keyboard texture {new_dims:?} failed: {err}");
                    false
                }
            };
            if !uploaded {
                detach_keyboard_texture_deferred(
                    overlays,
                    keyboard_texture,
                    keyboard_tex_dims,
                    keyboard_delayed_releases,
                    frame_index,
                );
            }
        } else if let Some(tex) = keyboard_texture.as_ref() {
            let mask = defer_gpu_submit.then_some(pending_submit_mask);
            let _ = Self::upload_output(
                scratch_bgra,
                d3d,
                overlays,
                OverlayId::Keyboard,
                tex,
                out,
                mask,
            );
        }
    }

    /// Re-renders the entire keyboard with the active theme palette and uploads it.
    pub fn render_and_upload_keyboard_full(&mut self, d3d: &D3dContext, overlays: &OverlayManager) {
        let Self {
            active_palette,
            scratch_bgra,
            fonts,
            keyboard_renderer,
            keyboard_tex_dims,
            keyboard_texture,
            ..
        } = self;
        let out = keyboard_renderer.render_full(active_palette, fonts);
        if *keyboard_tex_dims != (out.width, out.height) {
            return;
        }
        let Some(tex) = keyboard_texture.as_ref() else {
            return;
        };
        let _ = Self::upload_output(
            scratch_bgra,
            d3d,
            overlays,
            OverlayId::Keyboard,
            tex,
            out,
            None,
        );
    }
}
