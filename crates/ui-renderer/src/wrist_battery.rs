use domain::{
    AppState, DeviceBattery, Language, MAX_TRACKED_DEVICES, ThemePalette, WRIST_BATTERY_TEX_HEIGHT,
    WRIST_BATTERY_TEX_WIDTH,
};

use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

mod draw;

/// Immutable battery satellite snapshot passed to [`WristBatteryRenderer::render`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristBatteryRenderSnapshot {
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub scroll_row: usize,
    pub language: Language,
}

impl WristBatteryRenderSnapshot {
    /// Captures current wrist battery state from [`AppState`].
    #[must_use]
    pub fn from_state(state: &AppState) -> Self {
        let cfg = state.effective_config();
        Self {
            batteries: state.wrist.last_batteries,
            scroll_row: state.wrist.battery_scroll_row,
            language: cfg.ui.language,
        }
    }
}

/// Offscreen renderer for the right wrist battery satellite (`424 x 424`).
pub struct WristBatteryRenderer {
    surface: GlassSurface,
    last_snapshot: Option<WristBatteryRenderSnapshot>,
    last_palette: Option<ThemePalette>,
    render_count: u64,
}

impl Default for WristBatteryRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WristBatteryRenderer {
    /// Creates a new `424 x 424` battery satellite renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT)
            .expect("424x424 battery surface dimensions are valid");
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
        (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT)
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
        snap: &WristBatteryRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        if self.last_snapshot == Some(*snap) && self.last_palette == Some(*palette) {
            return self.surface.output(DirtyRect::default());
        }
        self.render_full(snap, palette, fonts);
        self.last_snapshot = Some(*snap);
        self.last_palette = Some(*palette);
        self.render_count = self.render_count.saturating_add(1);
        self.surface.output(DirtyRect::full(
            WRIST_BATTERY_TEX_WIDTH,
            WRIST_BATTERY_TEX_HEIGHT,
        ))
    }

    fn render_full(
        &mut self,
        snap: &WristBatteryRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) {
        self.surface.clear_base();
        self.surface.draw_base_glass_panel(
            RectF::new(
                0.0,
                0.0,
                WRIST_BATTERY_TEX_WIDTH as f32,
                WRIST_BATTERY_TEX_HEIGHT as f32,
            ),
            28.0,
            palette,
        );
        self.surface.reset_work_from_base();
        draw::draw_grid(&mut self.surface, snap, palette, fonts);
    }
}
