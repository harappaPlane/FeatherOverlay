use domain::{KeyDef, KeyVisualState, KeyboardLayout, KeyboardLayoutKind};
use tiny_skia::{Color, Pixmap};

use crate::keyboard_glyphs::draw_key_cap;

/// Width of the VR keyboard offscreen texture (pixels).
pub const KEYBOARD_TEX_WIDTH: u32 = 1024;

/// Height of the VR keyboard offscreen texture (pixels).
pub const KEYBOARD_TEX_HEIGHT: u32 = 384;

const MAX_KEY_SLOTS: usize = 128;

/// Pixel sub-rectangle updated by differential rendering (`D3D11_BOX`-ready).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl DirtyRect {
    /// Returns the full `1024 x 384` keyboard texture rectangle.
    #[must_use]
    pub const fn full_keyboard() -> Self {
        Self {
            x: 0,
            y: 0,
            width: KEYBOARD_TEX_WIDTH,
            height: KEYBOARD_TEX_HEIGHT,
        }
    }
}

/// Pure CPU `tiny-skia` renderer for the `1024 x 384` BGRA8 VR keyboard texture.
///
/// Renders the full base texture on startup or layout switch, and performs
/// per-key `dirty_rect` differential redraws when hover/press/sticky state changes.
pub struct KeyboardRenderer {
    layout: KeyboardLayout,
    pixmap: Pixmap,
    bgra_buffer: Vec<u8>,
    key_states: [KeyVisualState; MAX_KEY_SLOTS],
}

impl KeyboardRenderer {
    /// Creates a new keyboard renderer and renders the initial base texture for `kind`.
    #[must_use]
    pub fn new(kind: KeyboardLayoutKind) -> Self {
        let pixmap = Pixmap::new(KEYBOARD_TEX_WIDTH, KEYBOARD_TEX_HEIGHT)
            .expect("1024x384 pixmap dimensions are valid");
        let bgra_buffer = vec![0u8; (KEYBOARD_TEX_WIDTH * KEYBOARD_TEX_HEIGHT * 4) as usize];
        let mut renderer = Self {
            layout: KeyboardLayout::for_kind(kind),
            pixmap,
            bgra_buffer,
            key_states: [KeyVisualState::Normal; MAX_KEY_SLOTS],
        };
        renderer.render_all();
        renderer
    }

    /// Returns the currently active keyboard layout kind.
    #[must_use]
    pub const fn layout_kind(&self) -> KeyboardLayoutKind {
        self.layout.kind
    }

    /// Returns texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (KEYBOARD_TEX_WIDTH, KEYBOARD_TEX_HEIGHT)
    }

    /// Returns the full `1024 x 384` BGRA8 pixel buffer for GPU upload.
    #[must_use]
    pub fn bgra_bytes(&self) -> &[u8] {
        &self.bgra_buffer
    }

    /// Returns the currently tracked visual state of `key_idx`.
    #[must_use]
    pub fn key_state(&self, key_idx: u8) -> KeyVisualState {
        self.key_states
            .get(usize::from(key_idx))
            .copied()
            .unwrap_or(KeyVisualState::Normal)
    }

    /// Switches keyboard layout (JIS / US), resets key states, and redraws the full texture.
    pub fn set_layout(&mut self, kind: KeyboardLayoutKind) -> DirtyRect {
        self.layout = KeyboardLayout::for_kind(kind);
        self.key_states = [KeyVisualState::Normal; MAX_KEY_SLOTS];
        self.render_all();
        DirtyRect::full_keyboard()
    }

    /// Computes the clamped pixel [`DirtyRect`] corresponding to a key's normalized UV bounds.
    #[must_use]
    pub fn key_pixel_rect(key: &KeyDef) -> DirtyRect {
        let w = KEYBOARD_TEX_WIDTH as f32;
        let h = KEYBOARD_TEX_HEIGHT as f32;
        let x0 = (key.u_min.clamp(0.0, 1.0) * w).floor() as u32;
        let y0 = (key.v_min.clamp(0.0, 1.0) * h).floor() as u32;
        let x1 = (key.u_max.clamp(0.0, 1.0) * w).ceil() as u32;
        let y1 = (key.v_max.clamp(0.0, 1.0) * h).ceil() as u32;

        let x = x0.min(KEYBOARD_TEX_WIDTH.saturating_sub(1));
        let y = y0.min(KEYBOARD_TEX_HEIGHT.saturating_sub(1));
        let width = x1.saturating_sub(x).max(1).min(KEYBOARD_TEX_WIDTH - x);
        let height = y1.saturating_sub(y).max(1).min(KEYBOARD_TEX_HEIGHT - y);
        DirtyRect {
            x,
            y,
            width,
            height,
        }
    }

    /// Redraws a single key if its [`KeyVisualState`] changed, returning its [`DirtyRect`].
    ///
    /// Returns `None` if `key_idx` is invalid or the key already has `state`.
    pub fn redraw_key(&mut self, key_idx: u8, state: KeyVisualState) -> Option<DirtyRect> {
        let slot = usize::from(key_idx);
        if slot >= MAX_KEY_SLOTS {
            return None;
        }
        let key = self.layout.key_by_id(key_idx)?;
        if self.key_states[slot] == state {
            return None;
        }
        self.key_states[slot] = state;
        let rect = Self::key_pixel_rect(key);
        draw_key_cap(&mut self.pixmap, key, rect, state);
        self.sync_bgra_rect(rect);
        Some(rect)
    }

    fn render_all(&mut self) {
        self.pixmap.fill(Color::from_rgba8(24, 26, 32, 245));
        for key in self.layout.keys() {
            let rect = Self::key_pixel_rect(key);
            let state = self.key_state(key.id);
            draw_key_cap(&mut self.pixmap, key, rect, state);
        }
        self.sync_bgra_rect(DirtyRect::full_keyboard());
    }

    fn sync_bgra_rect(&mut self, rect: DirtyRect) {
        let src = self.pixmap.data();
        let stride = KEYBOARD_TEX_WIDTH as usize;
        for row in rect.y..(rect.y + rect.height) {
            let row_offset = (row as usize) * stride;
            for col in rect.x..(rect.x + rect.width) {
                let idx = (row_offset + col as usize) * 4;
                let r = src[idx];
                let g = src[idx + 1];
                let b = src[idx + 2];
                let a = src[idx + 3];
                self.bgra_buffer[idx] = b;
                self.bgra_buffer[idx + 1] = g;
                self.bgra_buffer[idx + 2] = r;
                self.bgra_buffer[idx + 3] = a;
            }
        }
    }
}
