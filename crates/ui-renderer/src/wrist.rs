use domain::{
    AppState, DeviceBattery, MAX_TRACKED_DEVICES, ThemePalette, WRIST_CARD_RADIUS_PX,
    WRIST_DOCK_PLATE_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WRIST_UPPER_PLATE_RECT, WallClockKey,
    WristButtonAction,
};

use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

mod diff;
mod home;
pub(crate) mod text;

fn rect_from_tuple((x, y, w, h): (u32, u32, u32, u32)) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// Immutable UI state snapshot passed to [`WristRenderer::render`] on `RedrawWristUi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristRenderSnapshot {
    pub clock: WallClockKey,
    pub hovered: Option<WristButtonAction>,
    pub pressed: Option<WristButtonAction>,
    pub media_player_visible: bool,
    pub battery_detail_open: bool,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub desktop_visible: bool,
    pub keyboard_visible: bool,
    pub can_add_window: bool,
    pub settings_visible: bool,
    pub language: domain::Language,
}

impl WristRenderSnapshot {
    /// Captures the current wrist watch UI snapshot from [`AppState`] and a wall clock key.
    #[must_use]
    pub fn from_state(state: &AppState, clock: WallClockKey) -> Self {
        let cfg = state.effective_config();
        Self {
            clock,
            hovered: state.wrist.hovered_btn,
            pressed: state.wrist.pressed_btn,
            media_player_visible: state.wrist.media_open,
            battery_detail_open: state.wrist.battery_open,
            batteries: state.wrist.last_batteries,
            desktop_visible: state.is_desktop_visible(),
            keyboard_visible: state.keyboard_visible,
            can_add_window: state.can_add_window(),
            settings_visible: state.settings.visible,
            language: cfg.ui.language,
        }
    }
}

/// Offscreen `tiny-skia` renderer for the wrist watch overlay (`512 x 424`).
pub struct WristRenderer {
    surface: GlassSurface,
    last_snapshot: Option<WristRenderSnapshot>,
    last_palette: Option<ThemePalette>,
    render_count: u64,
}

impl Default for WristRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WristRenderer {
    /// Creates a new `512 x 424` glass surface renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT)
            .expect("512x424 wrist surface dimensions are valid");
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
        (WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT)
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

    /// Renders `snap` and returns the premultiplied RGBA8 work buffer plus its dirty region.
    pub fn render(
        &mut self,
        snap: &WristRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        let full = self.last_snapshot.is_none()
            || self.last_palette != Some(*palette)
            || self
                .last_snapshot
                .is_some_and(|prev| prev.language != snap.language);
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
        self.surface
            .output(DirtyRect::full(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT))
    }

    fn render_full(
        &mut self,
        snap: &WristRenderSnapshot,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) {
        self.surface.clear_base();
        self.surface.draw_base_glass_panel(
            rect_from_tuple(WRIST_UPPER_PLATE_RECT),
            WRIST_CARD_RADIUS_PX,
            palette,
        );
        self.surface
            .draw_base_glass_panel(rect_from_tuple(WRIST_DOCK_PLATE_RECT), 52.0, palette);
        self.surface.reset_work_from_base();
        home::draw_home(&mut self.surface, snap, palette, fonts);
    }
}
