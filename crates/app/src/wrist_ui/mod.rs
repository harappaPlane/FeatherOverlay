mod draw;
pub(crate) mod glyphs;
mod style;

use domain::{AppConfig, AppState, DeviceBattery, MAX_TRACKED_DEVICES, WristButtonAction};
use tiny_skia::Pixmap;

/// Width of the wrist watch UI offscreen texture (4:3 matching `domain::WRIST_ASPECT_RATIO`).
pub const WRIST_TEX_WIDTH: u32 = 512;

/// Height of the wrist watch UI offscreen texture (4:3 matching `domain::WRIST_ASPECT_RATIO`).
pub const WRIST_TEX_HEIGHT: u32 = 384;

/// Immutable UI state snapshot passed to [`WristUiRenderer::render`] on `RedrawWristUi`.
#[derive(Debug, Clone, PartialEq)]
pub struct WristUiSnapshot {
    pub clock_hms: (u8, u8, u8),
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub quick_settings_open: bool,
    pub hovered_btn: Option<WristButtonAction>,
    pub pressed_btn: Option<WristButtonAction>,
    pub config: AppConfig,
    pub desktop_visible: bool,
    pub keyboard_visible: bool,
    pub current_monitor_idx: usize,
}

impl WristUiSnapshot {
    /// Captures the current wrist UI snapshot from [`AppState`] and a `(hh, mm, ss)` wall clock.
    #[must_use]
    pub fn from_state(state: &AppState, clock_hms: (u8, u8, u8)) -> Self {
        Self {
            clock_hms,
            batteries: state.wrist.last_batteries,
            quick_settings_open: state.wrist.quick_settings_open,
            hovered_btn: state.wrist.hovered_btn,
            pressed_btn: state.wrist.pressed_btn,
            config: *state.effective_config(),
            desktop_visible: state.desktop_visible,
            keyboard_visible: state.keyboard_visible,
            current_monitor_idx: state.current_monitor_idx,
        }
    }
}

/// Offscreen `tiny-skia` BGRA8 renderer for the wrist watch overlay.
///
/// Rendering is strictly event-driven (`RedrawWristUi`) so steady-state frames
/// incur zero rendering overhead.
pub struct WristUiRenderer {
    pixmap: Pixmap,
    bgra_buffer: Vec<u8>,
    render_count: u64,
}

impl Default for WristUiRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WristUiRenderer {
    /// Creates a new `512 x 384` BGRA8 wrist UI renderer with an initial blank buffer.
    #[must_use]
    pub fn new() -> Self {
        let pixmap = Pixmap::new(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT)
            .expect("512x384 wrist UI pixmap dimensions are valid");
        let bgra_buffer = vec![0u8; (WRIST_TEX_WIDTH * WRIST_TEX_HEIGHT * 4) as usize];
        Self {
            pixmap,
            bgra_buffer,
            render_count: 0,
        }
    }

    /// Returns texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT)
    }

    /// Returns the `512 x 384` BGRA8 pixel buffer for D3D11 upload.
    #[must_use]
    pub fn bgra_bytes(&self) -> &[u8] {
        &self.bgra_buffer
    }

    /// Returns the number of times [`Self::render`] has been invoked.
    #[must_use]
    pub const fn render_count(&self) -> u64 {
        self.render_count
    }

    /// Renders `snapshot` into the offscreen pixmap and converts RGBA -> BGRA8.
    pub fn render(&mut self, snapshot: &WristUiSnapshot) -> &[u8] {
        draw::draw_wrist_scene(&mut self.pixmap, snapshot);
        self.sync_bgra();
        self.render_count = self.render_count.saturating_add(1);
        &self.bgra_buffer
    }

    fn sync_bgra(&mut self) {
        let src = self.pixmap.data();
        let (dst_chunks, _) = self.bgra_buffer.as_chunks_mut::<4>();
        let (src_chunks, _) = src.as_chunks::<4>();
        for (dst_px, src_px) in dst_chunks.iter_mut().zip(src_chunks.iter()) {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = src_px[3];
        }
    }
}
