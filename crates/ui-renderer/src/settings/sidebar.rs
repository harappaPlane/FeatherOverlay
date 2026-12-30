use domain::{
    ALL_SETTINGS_CATEGORIES, SettingsCategory, SettingsHitTarget, SettingsRect, ThemePalette,
    sidebar_category_rect,
};

use crate::i18n::UiStrings;
use crate::{FontCache, FontRole, IconId};

use super::SettingsSnapshot;
use super::labels;
use super::paint::{self, Painter};

pub(super) fn draw(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
) {
    p.left_rounded_fill(1.0, 1.0, 223.0, 658.0, 21.0, palette.surface_muted);
    p.line(224.0, 1.0, 224.0, 659.0, 1.0, palette.border);
    draw_header(p, fonts, palette, strings);
    for cat in ALL_SETTINGS_CATEGORIES {
        draw_category_row(p, fonts, snap, palette, strings, cat);
    }
}

fn draw_header(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    palette: &ThemePalette,
    strings: &UiStrings,
) {
    let settings = &strings.settings;
    let badge = SettingsRect {
        x: 20.0,
        y: 24.0,
        w: 28.0,
        h: 28.0,
    };
    p.rounded_box(
        badge,
        8.0,
        Some(paint::with_alpha(palette.accent, 0.16)),
        Some((paint::with_alpha(palette.accent, 0.35), 1.0)),
    );
    p.icon(IconId::Palette, 25.0, 29.0, 18.0, 1.7, palette.accent);
    p.text(
        fonts,
        FontRole::UiMedium,
        15.0,
        &settings.panel_title,
        56.0,
        36.0,
        palette.text_primary,
    );
    p.text(
        fonts,
        FontRole::UiRegular,
        11.0,
        &settings.panel_subtitle,
        56.0,
        52.0,
        palette.text_secondary,
    );
}

fn draw_category_row(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    cat: SettingsCategory,
) {
    let rect = sidebar_category_rect(cat);
    let active = snap.state.active_category == cat;
    let hovered = snap.state.hovered == Some(SettingsHitTarget::Category(cat));
    let pressed = snap.state.pressed == Some(SettingsHitTarget::Category(cat));
    if active {
        p.rounded_box(
            rect,
            12.0,
            Some(paint::with_alpha(palette.accent, 0.12)),
            Some((paint::with_alpha(palette.accent, 0.26), 1.0)),
        );
    } else if pressed {
        p.rounded_box(rect, 12.0, Some(palette.surface_pressed), None);
    } else if hovered {
        p.rounded_box(rect, 12.0, Some(palette.surface_hover), None);
    }
    let icon_color = if active {
        palette.accent
    } else {
        palette.text_primary
    };
    p.icon(
        labels::category_icon(cat),
        rect.x + 14.0,
        rect.y + 12.0,
        20.0,
        1.7,
        icon_color,
    );
    p.text(
        fonts,
        FontRole::UiMedium,
        15.0,
        labels::category_title(cat, &strings.settings),
        rect.x + 44.0,
        rect.y + 27.5,
        palette.text_primary,
    );
    if active {
        p.circle(
            rect.x + rect.w - 16.0,
            rect.y + rect.h * 0.5,
            2.5,
            palette.accent,
        );
    }
}
