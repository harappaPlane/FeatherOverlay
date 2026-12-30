use domain::{Rgba8, SettingsHitTarget, ThemePalette, theme_tile_rect};

use crate::text_fit::truncate_with_ellipsis;
use crate::wrist::text::StackStr;
use crate::{FontCache, FontRole};

use super::SettingsSnapshot;
use super::paint::{self, Painter};

pub(super) fn draw(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    top_y: f32,
) {
    let count = snap.theme_swatches.len().min(snap.state.theme_count);
    for (idx, swatch) in snap.theme_swatches.iter().take(count).enumerate() {
        let tile = theme_tile_rect(idx, top_y);
        let active = snap.config.ui.theme.as_str() == swatch.name;
        let hovered = snap.state.hovered == Some(SettingsHitTarget::ThemeTile(idx));
        let pressed = snap.state.pressed == Some(SettingsHitTarget::ThemeTile(idx));
        let (fill, stroke) = if active {
            (
                paint::with_alpha(palette.accent, 0.12),
                paint::with_alpha(palette.accent, 0.55),
            )
        } else if pressed {
            (palette.surface_pressed, palette.border_hover)
        } else if hovered {
            (palette.surface_hover, palette.border_hover)
        } else {
            (palette.surface, palette.border)
        };
        p.rounded_box(tile, 12.0, Some(fill), Some((stroke, 1.0)));
        let panel = Rgba8::new(
            swatch.panel_rgb[0],
            swatch.panel_rgb[1],
            swatch.panel_rgb[2],
            255,
        );
        let accent = Rgba8::new(
            swatch.accent_rgb[0],
            swatch.accent_rgb[1],
            swatch.accent_rgb[2],
            255,
        );
        let sx = tile.x + 14.0;
        let sy = tile.y + (tile.h - 28.0) * 0.5;
        p.two_tone_circle(
            sx + 14.0,
            sy + 14.0,
            14.0,
            panel,
            accent,
            Rgba8::new(255, 255, 255, 90),
        );
        let max_w = (tile.w - 54.0 - 28.0).max(0.0);
        let mut name_buf = StackStr::<48>::new();
        let (name, _) = truncate_with_ellipsis(
            fonts,
            FontRole::UiMedium,
            13.0,
            swatch.name,
            max_w,
            &mut name_buf,
        );
        p.text(
            fonts,
            FontRole::UiMedium,
            13.0,
            name,
            tile.x + 54.0,
            tile.y + 34.0,
            palette.text_primary,
        );
        if active {
            p.circle(
                tile.x + tile.w - 18.0,
                tile.y + tile.h * 0.5,
                3.0,
                palette.accent,
            );
        }
    }
}
