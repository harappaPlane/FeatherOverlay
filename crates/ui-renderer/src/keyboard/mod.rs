mod content;
mod draw;
mod state;

use domain::{
    DIRTY_RECT_MARGIN_PX, KeyDef, KeyVisualState, KeyboardLayout, KeyboardLayoutKind,
    KeyboardLockStates, KeyboardSize, PANEL_RADIUS_PX, ThemePalette,
};

use self::state::effective_state;
use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

const MAX_KEY_SLOTS: usize = 128;

/// CPU 2D glass renderer for the 3-size virtual keyboard (`Minimum` / `Compact` / `FullSize`).
///
/// Caches the shadowless glass base plate in `GlassSurface::base` and restores `±2px`
/// dirty rects with raw pixel copies on per-key state changes so repeated hovers never
/// accumulate alpha.
pub struct KeyboardRenderer {
    layout: KeyboardLayout,
    surface: GlassSurface,
    key_states: [KeyVisualState; MAX_KEY_SLOTS],
    shift_active: bool,
    caps_active: bool,
    os_locks: KeyboardLockStates,
    base_rendered: bool,
}

impl KeyboardRenderer {
    /// Creates a new keyboard renderer for `(kind, size)`.
    #[must_use]
    pub fn new(kind: KeyboardLayoutKind, size: KeyboardSize) -> Self {
        let layout = KeyboardLayout::for_preset(kind, size);
        let (w, h) = layout.spec().dimensions();
        let surface = GlassSurface::new(w, h).expect("keyboard preset dimensions are non-zero");
        Self {
            layout,
            surface,
            key_states: [KeyVisualState::Normal; MAX_KEY_SLOTS],
            shift_active: false,
            caps_active: false,
            os_locks: KeyboardLockStates::default(),
            base_rendered: false,
        }
    }

    /// Returns the active keyboard layout kind (`Jis` / `Us`).
    #[must_use]
    pub const fn layout_kind(&self) -> KeyboardLayoutKind {
        self.layout.kind
    }

    /// Returns the active keyboard size preset (`Minimum` / `Compact` / `FullSize`).
    #[must_use]
    pub const fn keyboard_size(&self) -> KeyboardSize {
        self.layout.size
    }

    /// Returns the current surface dimensions `(width_px, height_px)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        self.layout.spec().dimensions()
    }

    /// Returns the tracked visual state of `key_idx`.
    #[must_use]
    pub fn key_state(&self, key_idx: u8) -> KeyVisualState {
        self.key_states
            .get(usize::from(key_idx))
            .copied()
            .unwrap_or(KeyVisualState::Normal)
    }

    /// Projects a key's normalized UV bounds to clamped pixel coordinates on the current surface.
    #[must_use]
    pub fn key_pixel_rect(&self, key: &KeyDef) -> DirtyRect {
        let (tex_w, tex_h) = self.dimensions();
        let w = tex_w as f32;
        let h = tex_h as f32;
        let x0 = (key.u_min.clamp(0.0, 1.0) * w).floor() as u32;
        let y0 = (key.v_min.clamp(0.0, 1.0) * h).floor() as u32;
        let x1 = (key.u_max.clamp(0.0, 1.0) * w).ceil() as u32;
        let y1 = (key.v_max.clamp(0.0, 1.0) * h).ceil() as u32;

        let x = x0.min(tex_w.saturating_sub(1));
        let y = y0.min(tex_h.saturating_sub(1));
        let width = x1.saturating_sub(x).max(1).min(tex_w - x);
        let height = y1.saturating_sub(y).max(1).min(tex_h - y);
        DirtyRect::new(x, y, width, height)
    }

    /// Switches layout/size preset, resets key states, reallocates surface on resize, and renders full.
    pub fn set_layout(
        &mut self,
        kind: KeyboardLayoutKind,
        size: KeyboardSize,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        let next_layout = KeyboardLayout::for_preset(kind, size);
        let (next_w, next_h) = next_layout.spec().dimensions();
        if (next_w, next_h) != (self.surface.width(), self.surface.height()) {
            self.surface =
                GlassSurface::new(next_w, next_h).expect("keyboard preset dimensions are non-zero");
        }
        self.layout = next_layout;
        self.key_states = [KeyVisualState::Normal; MAX_KEY_SLOTS];
        self.render_full(palette, fonts)
    }

    /// Rebuilds the cached glass base plate and renders all keys with their current visual states.
    pub fn render_full(
        &mut self,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        let (w, h) = self.dimensions();
        self.surface.clear_base();
        self.surface.draw_base_glass_panel(
            RectF::new(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0),
            PANEL_RADIUS_PX,
            palette,
        );
        self.surface.reset_work_from_base();
        for key in self.layout.keys() {
            let rect = self.key_pixel_rect(key);
            let state = effective_state(key, self.key_state(key.id), self.os_locks);
            let modifiers = (self.shift_active, self.caps_active);
            draw::draw_key_cap(
                &mut self.surface,
                key,
                rect,
                state,
                modifiers,
                palette,
                fonts,
            );
        }
        self.base_rendered = true;
        self.surface.output(DirtyRect::full(w, h))
    }

    /// Incrementally redraws a single key if its visual state changed, returning `±2px` dirty output.
    ///
    /// Returns `None` if `key_idx` is invalid or already in `state`.
    pub fn redraw_key(
        &mut self,
        key_idx: u8,
        state: KeyVisualState,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> Option<RenderOutput<'_>> {
        let slot = usize::from(key_idx);
        if slot >= MAX_KEY_SLOTS {
            return None;
        }
        let key = self.layout.key_by_id(key_idx)?;
        if self.key_states[slot] == state {
            return None;
        }
        self.key_states[slot] = state;
        if !self.base_rendered {
            return Some(self.render_full(palette, fonts));
        }
        let (w, h) = self.dimensions();
        let rect = self.key_pixel_rect(key);
        let dirty = rect.with_margin(DIRTY_RECT_MARGIN_PX, w, h);
        self.surface.restore_rect_from_base(dirty);
        let draw_state = effective_state(key, state, self.os_locks);
        let modifiers = (self.shift_active, self.caps_active);
        draw::draw_key_cap(
            &mut self.surface,
            key,
            rect,
            draw_state,
            modifiers,
            palette,
            fonts,
        );
        Some(self.surface.output(dirty))
    }

    /// Returns the current work surface as premultiplied RGBA8 pixels.
    #[must_use]
    pub fn pixels_rgba_pm(&self) -> &[u8] {
        self.surface.output(DirtyRect::default()).pixels_rgba_pm
    }
}
