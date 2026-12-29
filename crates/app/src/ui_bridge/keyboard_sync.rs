use domain::{AppState, KeyboardLayoutKind, KeyboardLockStates, KeyboardSize, OverlayId};
use platform_win::D3dContext;
use vr_openvr::OverlayManager;

use super::UiBridge;

impl UiBridge {
    /// Updates cached visual modifier state used by the keyboard renderer.
    pub fn sync_keyboard_modifiers(
        &mut self,
        shift_active: bool,
        caps_active: bool,
        os_locks: KeyboardLockStates,
    ) {
        self.keyboard_renderer
            .set_visual_modifiers(shift_active, caps_active, os_locks);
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
                super::keyboard::detach_keyboard_texture_deferred(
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

    /// Syncs modifier visuals from `state`, re-renders the full keyboard, and uploads it.
    pub fn render_and_upload_keyboard_full_for_state(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        state: &AppState,
    ) {
        self.keyboard_renderer.set_visual_modifiers(
            state.keyboard.is_shift_active(),
            state.keyboard.os_locks.caps_lock,
            state.keyboard.os_locks,
        );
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
        let out = keyboard_renderer.render_full(active_palette, fonts);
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
