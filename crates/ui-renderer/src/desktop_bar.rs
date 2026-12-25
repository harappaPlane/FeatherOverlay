use domain::{
    AppState, BAR_POPOVER_CARD_PX, BAR_UPPER_PLATE_PX, DESKTOP_BAR_TEX_HEIGHT,
    DESKTOP_BAR_TEX_WIDTH, DesktopBarAction, PANEL_RADIUS_PX, ThemePalette, WindowId,
};

use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

mod diff;
mod draw;
mod popover;

fn rect_from_tuple((x, y, w, h): (u32, u32, u32, u32)) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// Immutable state snapshot passed to [`DesktopBarRenderer::render`] on `RedrawDesktopBar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopBarRenderSnapshot {
    pub window_id: WindowId,
    pub locked: bool,
    pub settings_open: bool,
    pub current_monitor_idx: usize,
    pub monitor_count: usize,
    pub fps: u32,
    pub opacity_percent: u8,
    pub hovered: Option<DesktopBarAction>,
    pub pressed: Option<DesktopBarAction>,
    pub language: domain::Language,
}

impl DesktopBarRenderSnapshot {
    /// Captures the desktop control bar UI snapshot for `window_id` from [`AppState`].
    ///
    /// Returns `None` when no active window exists for `window_id`.
    #[must_use]
    pub fn from_state(state: &AppState, window_id: WindowId) -> Option<Self> {
        let win = state.window(window_id)?;
        Some(Self {
            window_id,
            locked: win.locked,
            settings_open: !win.locked && state.is_settings_open(window_id),
            current_monitor_idx: win.monitor_idx,
            monitor_count: state.monitor_layout.monitors.len(),
            fps: win.fps,
            opacity_percent: win.opacity_percent(),
            hovered: win.bar.hovered,
            pressed: win.bar.pressed,
            language: state.effective_config().ui.language,
        })
    }
}

/// Offscreen `tiny-skia` renderer for a single window's desktop control bar (`640 x 480`).
///
/// Keeps a cached shadowless glass base plate (`GlassSurface::base`) and a submission work
/// buffer (`GlassSurface::work`). When `settings_open == false`, the entire lower region
/// (`y >= 96`) remains fully transparent (`alpha == 0`) with no texture reallocation.
pub struct DesktopBarRenderer {
    surface: GlassSurface,
    last_snapshot: Option<DesktopBarRenderSnapshot>,
    last_palette: Option<ThemePalette>,
    render_count: u64,
}

impl Default for DesktopBarRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopBarRenderer {
    /// Creates a new fixed `640 x 480` glass surface renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
            .expect("640x480 desktop bar surface dimensions are valid");
        Self {
            surface,
            last_snapshot: None,
            last_palette: None,
            render_count: 0,
        }
    }

    /// Returns fixed texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    }

    /// Returns the number of non-empty renders performed so far.
    #[must_use]
    pub const fn render_count(&self) -> u64 {
        self.render_count
    }

    /// Forces a full base/work redraw on the next [`Self::render`] call.
    pub fn invalidate(&mut self) {
        self.last_snapshot = None;
        self.last_palette = None;
    }

    /// Returns the current work surface as premultiplied RGBA8 pixels.
    #[must_use]
    pub fn pixels_rgba_pm(&self) -> &[u8] {
        self.surface.output(DirtyRect::default()).pixels_rgba_pm
    }

    /// Renders `snap` and returns the premultiplied RGBA8 work buffer plus its dirty region.
    pub fn render(
        &mut self,
        snap: &DesktopBarRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        let full = self.last_snapshot.is_none()
            || self.last_palette != Some(*palette)
            || self.last_snapshot.is_some_and(|prev| {
                prev.settings_open != snap.settings_open
                    || prev.window_id != snap.window_id
                    || prev.language != snap.language
                    || (snap.settings_open && prev.monitor_count != snap.monitor_count)
            });

        if !full && let Some(prev) = self.last_snapshot {
            let dirty = diff::apply_partial(&mut self.surface, &prev, snap, palette, fonts);
            self.last_snapshot = Some(*snap);
            self.last_palette = Some(*palette);
            if !dirty.is_empty() {
                self.render_count = self.render_count.saturating_add(1);
            }
            return self.surface.output(dirty);
        }

        self.render_full(snap, palette, fonts);
        self.last_snapshot = Some(*snap);
        self.last_palette = Some(*palette);
        self.render_count = self.render_count.saturating_add(1);
        self.surface.output(DirtyRect::full(
            DESKTOP_BAR_TEX_WIDTH,
            DESKTOP_BAR_TEX_HEIGHT,
        ))
    }

    fn render_full(
        &mut self,
        snap: &DesktopBarRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) {
        self.surface.clear_base();
        self.surface.draw_base_glass_panel(
            rect_from_tuple(BAR_UPPER_PLATE_PX),
            PANEL_RADIUS_PX,
            palette,
        );
        if snap.settings_open {
            self.surface.draw_base_glass_panel(
                rect_from_tuple(BAR_POPOVER_CARD_PX),
                PANEL_RADIUS_PX,
                palette,
            );
        }
        self.surface.reset_work_from_base();
        draw::draw_upper_bar(&mut self.surface, snap, palette);
        if snap.settings_open {
            popover::draw_popover(&mut self.surface, snap, palette, fonts);
        }
    }
}
