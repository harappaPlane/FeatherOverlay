use std::sync::atomic::{AtomicU64, Ordering};

use domain::{KeyboardLayoutKind, KeyboardSize, MAX_DESKTOP_WINDOWS, OverlayId, ThemePalette};
use platform_win::{D3dContext, DelayedReleaseQueue};
use ui_renderer::{
    DesktopBarRenderer, DirtyRect, FontCache, KeyboardRenderer, RenderOutput, WristRenderer,
};
use vr_openvr::OverlayManager;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

mod desktop_bar;
mod keyboard;
mod upload;
mod wrist;

static SUBMIT_ERR_COUNT: AtomicU64 = AtomicU64::new(0);

/// Computes the starting byte offset of `(x, y)` in a packed BGRA8 buffer of width `tex_width`.
#[must_use]
pub const fn subregion_byte_offset(x: u32, y: u32, tex_width: u32) -> usize {
    ((y as usize) * (tex_width as usize) + (x as usize)) * 4
}

/// Computes the byte row stride for a packed BGRA8 buffer of width `tex_width`.
#[must_use]
pub const fn subregion_row_pitch(tex_width: u32) -> u32 {
    tex_width * 4
}

/// Converts a clamped premultiplied RGBA8 sub-region to tightly packed BGRA8.
///
/// Returns `(x, y, width, height, row_pitch)` of the uploaded sub-region on success.
pub fn rgba_pm_to_bgra_region(
    src_rgba: &[u8],
    width: u32,
    height: u32,
    dirty: DirtyRect,
    scratch_bgra: &mut [u8],
) -> Option<(u32, u32, u32, u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    let clamped = dirty.clamp_to(width, height);
    if clamped.is_empty() {
        return None;
    }
    let src_required = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if src_rgba.len() < src_required {
        return None;
    }
    let region_bytes = (clamped.width as usize)
        .checked_mul(clamped.height as usize)?
        .checked_mul(4)?;
    if scratch_bgra.len() < region_bytes {
        return None;
    }
    let src_stride = width as usize * 4;
    let row_bytes = clamped.width as usize * 4;
    for row in 0..clamped.height {
        let src_start = (clamped.y as usize + row as usize) * src_stride + clamped.x as usize * 4;
        let dst_start = row as usize * row_bytes;
        let src_row = &src_rgba[src_start..src_start + row_bytes];
        let dst_row = &mut scratch_bgra[dst_start..dst_start + row_bytes];
        let (dst_pixels, _) = dst_row.as_chunks_mut::<4>();
        let (src_pixels, _) = src_row.as_chunks::<4>();
        for (dst_px, src_px) in dst_pixels.iter_mut().zip(src_pixels.iter()) {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = src_px[3];
        }
    }
    let pitch = clamped.width.checked_mul(4)?;
    Some((clamped.x, clamped.y, clamped.width, clamped.height, pitch))
}

/// CPU-side UI upload bridge and D3D11 texture lifecycle owner.
pub struct UiBridge {
    active_palette: ThemePalette,
    last_theme_generation: u64,
    scratch_bgra: Vec<u8>,
    fonts: FontCache,
    wrist_renderer: WristRenderer,
    keyboard_renderer: KeyboardRenderer,
    keyboard_tex_dims: (u32, u32),
    keyboard_texture: Option<ID3D11Texture2D>,
    keyboard_delayed_releases: DelayedReleaseQueue<ID3D11Texture2D>,
    wrist_texture: Option<ID3D11Texture2D>,
    desktop_bar_renderers: [Option<DesktopBarRenderer>; MAX_DESKTOP_WINDOWS],
    desktop_bar_textures: [Option<ID3D11Texture2D>; MAX_DESKTOP_WINDOWS],
    desktop_bar_delayed_releases: DelayedReleaseQueue<ID3D11Texture2D>,
    last_frame_index: u64,
}

impl UiBridge {
    /// Creates a CPU-only bridge with default keyboard preset (`Jis` / `Compact`).
    #[must_use]
    pub fn new(initial_palette: ThemePalette, initial_generation: u64) -> Self {
        Self::with_keyboard(
            initial_palette,
            initial_generation,
            KeyboardLayoutKind::default(),
            KeyboardSize::default(),
        )
    }

    /// Creates a CPU-only bridge with preallocated BGRA scratch storage and explicit keyboard preset.
    #[must_use]
    pub fn with_keyboard(
        initial_palette: ThemePalette,
        initial_generation: u64,
        kb_layout: KeyboardLayoutKind,
        kb_size: KeyboardSize,
    ) -> Self {
        Self {
            active_palette: initial_palette,
            last_theme_generation: initial_generation,
            scratch_bgra: vec![0u8; 1280 * 620 * 4],
            fonts: FontCache::new(),
            wrist_renderer: WristRenderer::new(),
            keyboard_renderer: KeyboardRenderer::new(kb_layout, kb_size),
            keyboard_tex_dims: (0, 0),
            keyboard_texture: None,
            keyboard_delayed_releases: DelayedReleaseQueue::default(),
            wrist_texture: None,
            desktop_bar_renderers: [const { None }; MAX_DESKTOP_WINDOWS],
            desktop_bar_textures: [const { None }; MAX_DESKTOP_WINDOWS],
            desktop_bar_delayed_releases: DelayedReleaseQueue::default(),
            last_frame_index: 0,
        }
    }

    /// Drops retired UI D3D11 textures whose 3-frame retention window has elapsed.
    pub fn recycle_delayed_releases(&mut self, frame_index: u64) -> usize {
        self.last_frame_index = frame_index;
        self.keyboard_delayed_releases.recycle(frame_index)
            + self.desktop_bar_delayed_releases.recycle(frame_index)
    }

    /// Updates the active theme state and reports whether a repaint is required.
    pub fn sync_theme(&mut self, palette: ThemePalette, generation: u64) -> bool {
        let changed = generation != self.last_theme_generation || palette != self.active_palette;
        self.active_palette = palette;
        self.last_theme_generation = generation;
        changed
    }

    /// Returns the current active palette.
    #[must_use]
    pub const fn active_palette(&self) -> ThemePalette {
        self.active_palette
    }

    /// Returns the last observed theme generation.
    #[must_use]
    pub const fn last_theme_generation(&self) -> u64 {
        self.last_theme_generation
    }

    /// Converts `out` to BGRA8, uploads the dirty sub-region, and submits to OpenVR.
    ///
    /// Returns `true` when both the D3D11 region update and OpenVR submission succeeded.
    pub fn upload_render_output(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        id: OverlayId,
        tex: &ID3D11Texture2D,
        out: RenderOutput<'_>,
    ) -> bool {
        Self::upload_output(&mut self.scratch_bgra, d3d, overlays, id, tex, out)
    }

    /// Submits a D3D11 texture to OpenVR with rate-limited error logging.
    ///
    /// Returns `true` on success and `false` on submission error.
    pub fn submit_texture(overlays: &OverlayManager, id: OverlayId, tex: &ID3D11Texture2D) -> bool {
        let raw = D3dContext::texture_raw_ptr(tex);
        // SAFETY: `tex` remains alive while bound and owned by this bridge.
        match unsafe { overlays.submit_d3d11_texture(id, raw) } {
            Ok(()) => true,
            Err(err) => {
                let count = SUBMIT_ERR_COUNT.fetch_add(1, Ordering::Relaxed);
                if count == 0 || count.is_multiple_of(60) {
                    eprintln!("[overlay] submit_d3d11_texture({id:?}) failed: {err}");
                }
                false
            }
        }
    }
}
