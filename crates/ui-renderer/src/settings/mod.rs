//! Renderer for the floating settings panel (`1024 x 728`, `OverlayId::Settings`).
//!
//! Visual language: FeatherOverlay translucent glass with a two-pane layout,
//! monochrome stroke icons, hairline borders, and a single theme accent color.

use domain::{
    AppConfig, SETTINGS_CONTENT_VIEWPORT, SETTINGS_MAIN_RADIUS_PX, SETTINGS_MAIN_RECT,
    SETTINGS_TEX_HEIGHT, SETTINGS_TEX_WIDTH, SettingsState, ThemePalette,
};
use tiny_skia::{Color, Pixmap};

use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

mod blocked_apps;
mod content;
mod content_groups;
mod controls;
mod diff;
mod diff_config;
mod labels;
mod monitor_grid;
mod ornament;
mod paint;
mod paint_decor;
mod paint_paths;
mod sidebar;
mod sidebar_logo;
mod slider;
mod theme_grid;
mod value_fmt;

/// Dynamic theme swatch metadata passed from the app layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeSwatch<'a> {
    pub name: &'a str,
    pub panel_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
}

/// Connected monitor metadata for the initial-monitor tile grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorTileInfo {
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

/// Immutable state snapshot passed to [`SettingsRenderer::render`] on `RedrawSettings`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingsSnapshot<'a> {
    pub config: AppConfig,
    pub state: SettingsState,
    pub theme_swatches: &'a [ThemeSwatch<'a>],
    pub blocked_apps: &'a [String],
    pub monitors: &'a [MonitorTileInfo],
}

fn rect_from_tuple((x, y, w, h): (u32, u32, u32, u32)) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// Offscreen `tiny-skia` renderer for the floating settings panel (`1024 x 728`).
pub struct SettingsRenderer {
    surface: GlassSurface,
    content_layer: Pixmap,
    last_key: Option<u64>,
    render_count: u64,
}

impl Default for SettingsRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsRenderer {
    /// Creates a new `1024 x 728` settings panel renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(SETTINGS_TEX_WIDTH, SETTINGS_TEX_HEIGHT)
            .expect("1024x728 settings surface dimensions are valid");
        let vp = SETTINGS_CONTENT_VIEWPORT;
        let content_layer = Pixmap::new(vp.w as u32, vp.h as u32)
            .expect("800x576 content viewport dimensions are valid");
        Self {
            surface,
            content_layer,
            last_key: None,
            render_count: 0,
        }
    }

    /// Returns texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (SETTINGS_TEX_WIDTH, SETTINGS_TEX_HEIGHT)
    }

    /// Returns the number of non-empty renders performed so far.
    #[must_use]
    pub const fn render_count(&self) -> u64 {
        self.render_count
    }

    /// Forces a full redraw on the next [`Self::render`] call.
    pub fn invalidate(&mut self) {
        self.last_key = None;
    }

    /// Renders `snap` and returns the premultiplied RGBA8 work buffer plus its dirty region.
    pub fn render(
        &mut self,
        snap: &SettingsSnapshot<'_>,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        let key = diff::state_key(snap, palette);
        if self.last_key == Some(key) {
            return self.surface.output(DirtyRect::default());
        }
        self.render_all(snap, palette, fonts);
        self.last_key = Some(key);
        self.render_count = self.render_count.saturating_add(1);
        self.surface
            .output(DirtyRect::full(SETTINGS_TEX_WIDTH, SETTINGS_TEX_HEIGHT))
    }

    fn render_all(
        &mut self,
        snap: &SettingsSnapshot<'_>,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) {
        let strings = crate::i18n::strings(snap.config.ui.language);
        self.surface.clear_base();
        self.surface.draw_base_glass_panel(
            rect_from_tuple(SETTINGS_MAIN_RECT),
            SETTINGS_MAIN_RADIUS_PX,
            palette,
        );
        self.surface.reset_work_from_base();
        {
            let work = self.surface.work_pixmap_mut();
            let mut painter = paint::Painter::new(work, 0.0, 0.0);
            sidebar::draw(&mut painter, fonts, snap, palette, strings);
        }
        let vp = SETTINGS_CONTENT_VIEWPORT;
        self.content_layer.fill(Color::TRANSPARENT);
        {
            let mut painter = paint::Painter::new(&mut self.content_layer, -vp.x, -vp.y);
            content::draw(&mut painter, snap, palette, fonts, strings);
        }
        paint_decor::blit(
            self.surface.work_pixmap_mut(),
            vp.x as i32,
            vp.y as i32,
            &self.content_layer,
        );
        {
            let work = self.surface.work_pixmap_mut();
            let mut painter = paint::Painter::new(work, 0.0, 0.0);
            content::draw_header(&mut painter, snap, palette, fonts, strings);
            ornament::draw(&mut painter, snap, palette);
        }
    }
}
