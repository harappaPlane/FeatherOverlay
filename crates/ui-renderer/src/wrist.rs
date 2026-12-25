use domain::{
    AppState, DeviceBattery, Hand, KeyboardLayoutKind, KeyboardSize, MAX_TRACKED_DEVICES,
    ThemeName, ThemePalette, WRIST_CARD_RADIUS_PX, WRIST_DOCK_PLATE_RECT,
    WRIST_EXPANDED_PLATE_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WRIST_UPPER_PLATE_RECT,
    WallClockKey, WristButtonAction, WristToast, WristView,
};

use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

mod diff;
mod home;
mod text;
mod views;

fn rect_from_tuple((x, y, w, h): (u32, u32, u32, u32)) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// Immutable UI state snapshot passed to [`WristRenderer::render`] on `RedrawWristUi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristRenderSnapshot {
    pub clock: WallClockKey,
    pub view: WristView,
    pub hovered: Option<WristButtonAction>,
    pub pressed: Option<WristButtonAction>,
    pub active_toast: Option<WristToast>,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub desktop_visible: bool,
    pub keyboard_visible: bool,
    pub can_add_window: bool,
    pub theme_name: ThemeName,
    pub reduce_transparency: bool,
    pub diagonal_meters: f32,
    pub keyboard_layout: KeyboardLayoutKind,
    pub keyboard_size: KeyboardSize,
    pub wrist_hand: Hand,
    pub block_vr_input: bool,
    pub language: domain::Language,
}

impl WristRenderSnapshot {
    /// Captures the current wrist watch UI snapshot from [`AppState`] and a wall clock key.
    #[must_use]
    pub fn from_state(state: &AppState, clock: WallClockKey) -> Self {
        let cfg = state.effective_config();
        Self {
            clock,
            view: state.wrist.view,
            hovered: state.wrist.hovered_btn,
            pressed: state.wrist.pressed_btn,
            active_toast: state.wrist.active_toast(),
            batteries: state.wrist.last_batteries,
            desktop_visible: state.is_desktop_visible(),
            keyboard_visible: state.keyboard_visible,
            can_add_window: state.can_add_window(),
            theme_name: cfg.ui.theme,
            reduce_transparency: cfg.ui.reduce_transparency,
            diagonal_meters: cfg.display.diagonal_meters,
            keyboard_layout: cfg.keyboard.layout,
            keyboard_size: cfg.keyboard.size,
            wrist_hand: cfg.wrist.hand,
            block_vr_input: cfg.input.block_vr_input,
            language: cfg.ui.language,
        }
    }
}

/// Offscreen `tiny-skia` renderer for the wrist watch overlay (`512 x 620`).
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
    /// Creates a new `512 x 620` glass surface renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT)
            .expect("512x620 wrist surface dimensions are valid");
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
            || self.last_snapshot.is_some_and(|prev| {
                prev.view != snap.view
                    || prev.theme_name != snap.theme_name
                    || prev.reduce_transparency != snap.reduce_transparency
                    || prev.language != snap.language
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
        match snap.view {
            WristView::Home => {
                self.surface.draw_base_glass_panel(
                    rect_from_tuple(WRIST_UPPER_PLATE_RECT),
                    WRIST_CARD_RADIUS_PX,
                    palette,
                );
                self.surface.draw_base_glass_panel(
                    rect_from_tuple(WRIST_DOCK_PLATE_RECT),
                    52.0,
                    palette,
                );
            }
            WristView::BatteryDetail | WristView::QuickSettings => {
                self.surface.draw_base_glass_panel(
                    rect_from_tuple(WRIST_EXPANDED_PLATE_RECT),
                    WRIST_CARD_RADIUS_PX,
                    palette,
                );
            }
        }
        self.surface.reset_work_from_base();
        match snap.view {
            WristView::Home => home::draw_home(&mut self.surface, snap, palette, fonts),
            WristView::BatteryDetail => {
                views::draw_battery_detail(&mut self.surface, snap, palette, fonts);
            }
            WristView::QuickSettings => {
                views::draw_quick_settings(&mut self.surface, snap, palette, fonts);
            }
        }
        home::draw_toast(&mut self.surface, snap, palette, fonts);
    }
}
