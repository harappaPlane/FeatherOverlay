use domain::{
    Language, ThemePalette, WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT,
    WRIST_MEDIA_TEX_WIDTH, WristMediaHit,
};

use crate::{DirtyRect, FontCache, GlassSurface, RectF, RenderOutput};

mod key;
mod seek;
mod upper;

use self::key::MediaVisualKey;

/// Immutable media player snapshot passed to [`WristMediaRenderer::render`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristMediaRenderSnapshot<'a> {
    pub has_session: bool,
    pub is_playing: bool,
    pub can_seek: bool,
    pub position_secs: u32,
    pub duration_secs: u32,
    pub generation: u64,
    pub title: &'a str,
    pub artist: &'a str,
    pub artwork_rgba_pm: Option<&'a [u8]>,
    pub hovered: Option<WristMediaHit>,
    pub pressed: Option<WristMediaHit>,
    pub language: Language,
}

/// Offscreen renderer for the upper wrist media satellite (`512 x 116`).
pub struct WristMediaRenderer {
    surface: GlassSurface,
    last_key: Option<MediaVisualKey>,
    last_seek_milli: u16,
    render_count: u64,
}

impl Default for WristMediaRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WristMediaRenderer {
    /// Creates a new `512 x 116` media satellite renderer.
    #[must_use]
    pub fn new() -> Self {
        let surface = GlassSurface::new(WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT)
            .expect("512x116 media surface dimensions are valid");
        Self {
            surface,
            last_key: None,
            last_seek_milli: 0,
            render_count: 0,
        }
    }

    /// Returns texture dimensions `(width, height)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT)
    }

    /// Returns the number of non-empty renders performed so far.
    #[must_use]
    pub const fn render_count(&self) -> u64 {
        self.render_count
    }

    /// Forces a full redraw on the next [`Self::render`] call.
    pub fn invalidate(&mut self) {
        self.last_key = None;
        self.last_seek_milli = 0;
    }

    /// Renders `snap` and returns the premultiplied RGBA8 work buffer plus its dirty region.
    pub fn render(
        &mut self,
        snap: &WristMediaRenderSnapshot<'_>,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) -> RenderOutput<'_> {
        let key = MediaVisualKey::from_snapshot(snap, palette);
        let cur_seek_milli = (seek::seek_ratio(snap) * 1000.0).round().clamp(0.0, 1000.0) as u16;
        if self.last_key == Some(key) {
            if self.last_seek_milli != cur_seek_milli {
                self.last_seek_milli = cur_seek_milli;
                let dirty = DirtyRect::from_tuple(WRIST_MEDIA_SEEK_DIRTY_RECT);
                self.surface.restore_rect_from_base(dirty);
                seek::draw_seek(&mut self.surface, snap, palette);
                self.render_count = self.render_count.saturating_add(1);
                return self.surface.output(dirty);
            }
            return self.surface.output(DirtyRect::default());
        }
        self.render_full(snap, palette, fonts);
        self.last_key = Some(key);
        self.last_seek_milli = cur_seek_milli;
        self.render_count = self.render_count.saturating_add(1);
        self.surface.output(DirtyRect::full(
            WRIST_MEDIA_TEX_WIDTH,
            WRIST_MEDIA_TEX_HEIGHT,
        ))
    }

    fn render_full(
        &mut self,
        snap: &WristMediaRenderSnapshot<'_>,
        palette: &ThemePalette,
        fonts: &mut FontCache,
    ) {
        self.surface.clear_base();
        self.surface.draw_base_glass_panel(
            RectF::new(
                0.0,
                0.0,
                WRIST_MEDIA_TEX_WIDTH as f32,
                WRIST_MEDIA_TEX_HEIGHT as f32,
            ),
            28.0,
            palette,
        );
        self.surface.reset_work_from_base();
        upper::draw_upper(&mut self.surface, snap, palette, fonts);
        seek::draw_seek(&mut self.surface, snap, palette);
    }
}
