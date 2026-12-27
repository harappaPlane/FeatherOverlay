use std::collections::HashMap;
use std::path::PathBuf;

use domain::Rgba8;
use fontdue::{Font, FontSettings};
use tiny_skia::Pixmap;

mod fallback;
mod glyph;

use self::fallback::FallbackFonts;
use self::glyph::{CachedGlyph, composite_glyph};

const SORA_LIGHT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Sora-Light.ttf");
const IBM_PLEX_REGULAR_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/IBMPlexSansJP-Regular.ttf");
const IBM_PLEX_MEDIUM_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/IBMPlexSansJP-Medium.ttf");

/// Font role mapped to one of the three embedded OFL subsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    ClockLight,
    UiRegular,
    UiMedium,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    role: FontRole,
    px_bits: u32,
    ch: char,
}

/// Embedded font parser with a per-(role, size, glyph) raster cache.
pub struct FontCache {
    clock: Font,
    regular: Font,
    medium: Font,
    glyphs: HashMap<GlyphKey, CachedGlyph>,
    fallbacks: FallbackFonts,
}

impl Default for FontCache {
    fn default() -> Self {
        Self::new()
    }
}

impl FontCache {
    /// Parses all embedded fonts and prewarms common clock and UI glyphs.
    #[must_use]
    pub fn new() -> Self {
        Self::with_fallbacks(FallbackFonts::system_default())
    }

    /// Creates a [`FontCache`] using explicit fallback font file paths (useful for tests).
    #[must_use]
    pub fn with_fallback_paths(paths: Vec<PathBuf>) -> Self {
        Self::with_fallbacks(FallbackFonts::from_paths(paths))
    }

    fn with_fallbacks(fallbacks: FallbackFonts) -> Self {
        let mut cache = Self {
            clock: load_font(SORA_LIGHT_BYTES, "Sora-Light"),
            regular: load_font(IBM_PLEX_REGULAR_BYTES, "IBMPlexSansJP-Regular"),
            medium: load_font(IBM_PLEX_MEDIUM_BYTES, "IBMPlexSansJP-Medium"),
            glyphs: HashMap::new(),
            fallbacks,
        };
        cache.prewarm(FontRole::ClockLight, 92.0, "0123456789");
        cache.prewarm(FontRole::ClockLight, 73.6, ":");
        cache.prewarm(FontRole::UiRegular, 22.0, "0123456789/ ()日月火水木金土");
        cache.prewarm(FontRole::UiRegular, 18.0, "0123456789%-");
        cache.prewarm(FontRole::UiRegular, 15.0, "0123456789%");
        cache.prewarm(
            FontRole::UiMedium,
            22.0,
            "0123456789%HMDT左手右手残量低下バッテリー ",
        );
        cache.prewarm(FontRole::UiMedium, 18.0, "0123456789%透過度");
        cache
    }

    fn prewarm(&mut self, role: FontRole, px: f32, text: &str) {
        for ch in text.chars() {
            self.ensure_glyph(role, px, ch);
        }
    }

    fn font_for(&self, role: FontRole) -> &Font {
        match role {
            FontRole::ClockLight => &self.clock,
            FontRole::UiRegular => &self.regular,
            FontRole::UiMedium => &self.medium,
        }
    }

    fn key(role: FontRole, px: f32, ch: char) -> GlyphKey {
        GlyphKey {
            role,
            px_bits: px.to_bits(),
            ch,
        }
    }

    fn ensure_glyph(&mut self, role: FontRole, px: f32, ch: char) {
        let key = Self::key(role, px, ch);
        if self.glyphs.contains_key(&key) {
            return;
        }
        let has_primary = self.font_for(role).lookup_glyph_index(ch) != 0;
        let (metrics, bitmap) = if has_primary {
            self.font_for(role).rasterize(ch, px)
        } else if let Some(fb) = self.fallbacks.rasterize_fallback(ch, px) {
            fb
        } else {
            self.font_for(role).rasterize(ch, px)
        };
        self.glyphs.insert(key, CachedGlyph { metrics, bitmap });
    }

    /// Measures the horizontal advance of `text` in pixels.
    #[must_use]
    pub fn measure_text(&mut self, role: FontRole, px: f32, text: &str) -> f32 {
        if !px.is_finite() || px <= 0.0 {
            return 0.0;
        }
        let mut advance = 0.0;
        for ch in text.chars() {
            self.ensure_glyph(role, px, ch);
            if let Some(glyph) = self.glyphs.get(&Self::key(role, px, ch)) {
                advance += glyph.metrics.advance_width;
            }
        }
        advance
    }

    /// Returns `true` when the embedded font for `role` contains a glyph for `ch`.
    #[must_use]
    pub fn has_glyph(&self, role: FontRole, ch: char) -> bool {
        self.font_for(role).lookup_glyph_index(ch) != 0
    }

    /// Returns `true` when either the embedded font or a lazy Windows fallback contains `ch`.
    #[must_use]
    pub fn has_glyph_with_fallback(&mut self, role: FontRole, ch: char) -> bool {
        self.has_glyph(role, ch) || self.fallbacks.has_glyph(ch)
    }

    /// Returns the number of cached glyph raster entries.
    #[must_use]
    pub fn cached_glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    /// Draws `text` onto `pixmap` with premultiplied `SourceOver` compositing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_text_on(
        &mut self,
        pixmap: &mut Pixmap,
        role: FontRole,
        px: f32,
        text: &str,
        x: f32,
        baseline_y: f32,
        color: Rgba8,
        shadow: Option<Rgba8>,
    ) -> f32 {
        if !px.is_finite() || px <= 0.0 || !x.is_finite() || !baseline_y.is_finite() {
            return 0.0;
        }
        if let Some(sh) = shadow
            && sh.a() > 0
        {
            let mut pen = x;
            for ch in text.chars() {
                self.ensure_glyph(role, px, ch);
                if let Some(glyph) = self.glyphs.get(&Self::key(role, px, ch)) {
                    composite_glyph(pixmap, glyph, pen, baseline_y + 1.0, sh);
                    pen += glyph.metrics.advance_width;
                }
            }
        }
        let mut pen = x;
        for ch in text.chars() {
            self.ensure_glyph(role, px, ch);
            if let Some(glyph) = self.glyphs.get(&Self::key(role, px, ch)) {
                composite_glyph(pixmap, glyph, pen, baseline_y, color);
                pen += glyph.metrics.advance_width;
            }
        }
        pen - x
    }
}

fn load_font(bytes: &'static [u8], name: &str) -> Font {
    Font::from_bytes(bytes, FontSettings::default())
        .unwrap_or_else(|err| panic!("failed to parse embedded {name} font: {err}"))
}
