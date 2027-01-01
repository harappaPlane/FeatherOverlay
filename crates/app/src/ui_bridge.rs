use std::sync::atomic::{AtomicU64, Ordering};

use domain::{
    KeyboardLayoutKind, KeyboardSize, MAX_DESKTOP_WINDOWS, OverlayId, Rgba8, ThemePalette,
};
use platform_win::{D3dContext, DelayedReleaseQueue};
use ui_renderer::{
    DesktopBarRenderer, FontCache, KeyboardRenderer, RenderOutput, SettingsRenderer,
    WristBatteryRenderer, WristMediaRenderer, WristRenderer, WristToastRenderer,
};
use vr_openvr::OverlayManager;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

mod bgra_region;
mod desktop_bar;
mod desktop_bar_upload;
mod keyboard;
mod keyboard_sync;
mod laser;
mod satellite_cpu;
mod satellite_textures;
mod satellites;
mod settings;
mod upload;
mod wrist;

pub use bgra_region::{rgba_pm_to_bgra_region, subregion_byte_offset, subregion_row_pitch};
pub use upload::ui_submit_bit;

static SUBMIT_ERR_COUNT: AtomicU64 = AtomicU64::new(0);

const _: () = assert!(
    (1536 * 620 * 4)
        >= ((domain::SETTINGS_TEX_WIDTH as usize) * (domain::SETTINGS_TEX_HEIGHT as usize) * 4)
);

/// Diff returned by [`UiBridge::sync_theme_diff`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThemeSyncDiff {
    pub ui_changed: bool,
    pub laser_changed: bool,
}

/// CPU-side UI upload bridge and D3D11 texture lifecycle owner.
pub struct UiBridge {
    active_palette: ThemePalette,
    last_theme_generation: u64,
    scratch_bgra: Vec<u8>,
    fonts: FontCache,
    wrist_renderer: WristRenderer,
    wrist_media_renderer: WristMediaRenderer,
    wrist_battery_renderer: WristBatteryRenderer,
    wrist_toast_renderer: WristToastRenderer,
    keyboard_renderer: KeyboardRenderer,
    keyboard_tex_dims: (u32, u32),
    keyboard_texture: Option<ID3D11Texture2D>,
    keyboard_delayed_releases: DelayedReleaseQueue<ID3D11Texture2D>,
    wrist_texture: Option<ID3D11Texture2D>,
    wrist_media_texture: Option<ID3D11Texture2D>,
    wrist_battery_texture: Option<ID3D11Texture2D>,
    wrist_toast_texture: Option<ID3D11Texture2D>,
    laser_beam_texture: Option<ID3D11Texture2D>,
    laser_dot_texture: Option<ID3D11Texture2D>,
    applied_laser_color: Option<Rgba8>,
    settings_renderer: SettingsRenderer,
    settings_texture: Option<ID3D11Texture2D>,
    settings_upload_failed: bool,
    desktop_bar_renderers: [Option<DesktopBarRenderer>; MAX_DESKTOP_WINDOWS],
    desktop_bar_textures: [Option<ID3D11Texture2D>; MAX_DESKTOP_WINDOWS],
    desktop_bar_delayed_releases: DelayedReleaseQueue<ID3D11Texture2D>,
    defer_gpu_submit: bool,
    pending_submit_mask: u32,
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
            scratch_bgra: vec![0u8; 1536 * 620 * 4],
            fonts: FontCache::new(),
            wrist_renderer: WristRenderer::new(),
            wrist_media_renderer: WristMediaRenderer::new(),
            wrist_battery_renderer: WristBatteryRenderer::new(),
            wrist_toast_renderer: WristToastRenderer::new(),
            keyboard_renderer: KeyboardRenderer::new(kb_layout, kb_size),
            keyboard_tex_dims: (0, 0),
            keyboard_texture: None,
            keyboard_delayed_releases: DelayedReleaseQueue::default(),
            wrist_texture: None,
            wrist_media_texture: None,
            wrist_battery_texture: None,
            wrist_toast_texture: None,
            laser_beam_texture: None,
            laser_dot_texture: None,
            applied_laser_color: None,
            settings_renderer: SettingsRenderer::new(),
            settings_texture: None,
            settings_upload_failed: false,
            desktop_bar_renderers: [const { None }; MAX_DESKTOP_WINDOWS],
            desktop_bar_textures: [const { None }; MAX_DESKTOP_WINDOWS],
            desktop_bar_delayed_releases: DelayedReleaseQueue::default(),
            defer_gpu_submit: false,
            pending_submit_mask: 0,
            last_frame_index: 0,
        }
    }

    /// Drops retired UI D3D11 textures whose 3-frame retention window has elapsed.
    pub fn recycle_delayed_releases(&mut self, frame_index: u64) -> usize {
        self.last_frame_index = frame_index;
        self.keyboard_delayed_releases.recycle(frame_index)
            + self.desktop_bar_delayed_releases.recycle(frame_index)
    }

    /// Updates the active theme state and reports which UI/laser subsystems must refresh.
    pub fn sync_theme_diff(&mut self, palette: ThemePalette, generation: u64) -> ThemeSyncDiff {
        let ui_changed = generation != self.last_theme_generation || palette != self.active_palette;
        let laser_changed = palette.laser != self.active_palette.laser;
        self.active_palette = palette;
        self.last_theme_generation = generation;
        ThemeSyncDiff {
            ui_changed,
            laser_changed,
        }
    }

    /// Updates the active theme state and reports whether a repaint is required.
    pub fn sync_theme(&mut self, palette: ThemePalette, generation: u64) -> bool {
        self.sync_theme_diff(palette, generation).ui_changed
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
        Self::upload_output(&mut self.scratch_bgra, d3d, overlays, id, tex, out, None)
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
                    log::error!("[overlay] submit_d3d11_texture({id:?}) failed: {err}");
                }
                false
            }
        }
    }
}
