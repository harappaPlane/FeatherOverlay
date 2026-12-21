pub mod draw;
mod glyphs;
mod icons;
mod picker;

use domain::{AppState, DesktopBarAction, MAX_MONITORS};
use tiny_skia::Pixmap;

/// Width of the desktop control bar UI offscreen texture (3:2 matching `domain::DESKTOP_BAR_ASPECT_RATIO`).
pub const DESKTOP_BAR_TEX_WIDTH: u32 = 384;

/// Height of the desktop control bar UI offscreen texture (3:2 matching `domain::DESKTOP_BAR_ASPECT_RATIO`).
pub const DESKTOP_BAR_TEX_HEIGHT: u32 = 256;

/// Immutable UI state snapshot passed to [`DesktopBarRenderer::render`] on `RedrawDesktopBar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopBarSnapshot {
    pub locked: bool,
    pub picker_open: bool,
    pub hovered: Option<DesktopBarAction>,
    pub pressed: Option<DesktopBarAction>,
    pub current_monitor_idx: usize,
    pub monitor_count: usize,
    pub monitor_sizes: [(i32, i32); MAX_MONITORS],
}

impl DesktopBarSnapshot {
    /// Captures the current desktop control bar UI snapshot from [`AppState`].
    #[must_use]
    pub fn from_state(state: &AppState) -> Self {
        let mut monitor_sizes = [(0, 0); MAX_MONITORS];
        for (idx, monitor) in state
            .monitor_layout
            .monitors
            .iter()
            .take(MAX_MONITORS)
            .enumerate()
        {
            monitor_sizes[idx] = (monitor.width, monitor.height);
        }
        Self {
            locked: state.desktop_bar.locked,
            picker_open: state.desktop_bar.picker_open,
            hovered: state.desktop_bar.hovered,
            pressed: state.desktop_bar.pressed,
            current_monitor_idx: state.current_monitor_idx,
            monitor_count: state.monitor_layout.monitors.len(),
            monitor_sizes,
        }
    }
}

/// Offscreen `tiny-skia` BGRA8 renderer for the desktop control bar overlay.
///
/// Rendering is strictly event-driven (`RedrawDesktopBar`) so steady-state frames
/// incur zero rendering overhead.
pub struct DesktopBarRenderer {
    pixmap: Pixmap,
    bgra_buffer: Vec<u8>,
    render_count: u64,
}

impl Default for DesktopBarRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopBarRenderer {
    /// Creates a new `384 x 256` BGRA8 desktop bar renderer with an initial blank buffer.
    #[must_use]
    pub fn new() -> Self {
        let pixmap = Pixmap::new(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
            .expect("384x256 desktop bar pixmap dimensions are valid");
        let bgra_buffer = vec![0u8; (DESKTOP_BAR_TEX_WIDTH * DESKTOP_BAR_TEX_HEIGHT * 4) as usize];
        Self {
            pixmap,
            bgra_buffer,
            render_count: 0,
        }
    }

    /// Returns texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    }

    /// Returns the `384 x 256` BGRA8 pixel buffer for D3D11 upload.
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
    pub fn render(&mut self, snapshot: &DesktopBarSnapshot) -> &[u8] {
        draw::draw_desktop_bar(&mut self.pixmap, snapshot);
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
