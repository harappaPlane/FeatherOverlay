use domain::{
    AppState, Language, ThemePalette, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
    WRIST_TOAST_VISIBLE_SLOTS, WristToastEntry, WristToastHit,
};

use crate::{DirtyRect, FontCache, GlassSurface, RenderOutput};

mod card;
mod draw;

/// Immutable toast satellite snapshot passed to [`WristToastRenderer::render`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristToastRenderSnapshot {
    pub entries: [Option<WristToastEntry>; WRIST_TOAST_VISIBLE_SLOTS],
    pub total_count: usize,
    pub scroll_row: usize,
    pub hovered: Option<WristToastHit>,
    pub pressed: Option<WristToastHit>,
    pub language: Language,
}

impl WristToastRenderSnapshot {
    /// Captures the visible toast stack and scroll/hover state from [`AppState`].
    #[must_use]
    pub fn from_state(state: &AppState) -> Self {
        let cfg = state.effective_config();
        let list = &state.wrist.toast_list;
        Self {
            entries: list.visible_entries(),
            total_count: list.len(),
            scroll_row: list.scroll_row(),
            hovered: state.wrist.toast_hovered,
            pressed: state.wrist.toast_pressed,
            language: cfg.ui.language,
        }
    }
}

/// Offscreen renderer for the left wrist toast satellite (`424 x 468`).
pub struct WristToastRenderer {
    surface: GlassSurface,
    last_snapshot: Option<WristToastRenderSnapshot>,
    last_palette: Option<ThemePalette>,
    render_count: u64,
}

impl Default for WristToastRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WristToastRenderer {
    /// Creates a new `424 x 468` toast satellite renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT)
            .expect("424x468 toast surface dimensions are valid");
        Self {
            surface,
            last_snapshot: None,
            last_palette: None,
            render_count: 0,
        }
    }

    /// Returns texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT)
    }

    /// Returns the number of non-empty renders performed so far.
    #[must_use]
    pub const fn render_count(&self) -> u64 {
        self.render_count
    }

    /// Forces a full redraw on the next [`Self::render`] call.
    pub fn invalidate(&mut self) {
        self.last_snapshot = None;
        self.last_palette = None;
    }

    /// Renders `snap` and returns the premultiplied RGBA8 work buffer plus its dirty region.
    pub fn render(
        &mut self,
        snap: &WristToastRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        if self.last_snapshot == Some(*snap) && self.last_palette == Some(*palette) {
            return self.surface.output(DirtyRect::default());
        }
        self.surface.clear_base();
        self.surface.reset_work_from_base();
        if snap.total_count > 0 {
            draw::draw_all(&mut self.surface, snap, palette, fonts);
        }
        self.last_snapshot = Some(*snap);
        self.last_palette = Some(*palette);
        self.render_count = self.render_count.saturating_add(1);
        self.surface.output(DirtyRect::full(
            WRIST_TOAST_TEX_WIDTH,
            WRIST_TOAST_TEX_HEIGHT,
        ))
    }
}
