use domain::{
    BORDER_WIDTH_PX, KEY_RADIUS_PX, KeyDef, KeyKind, KeyVisualState, Rgba8, ThemePalette,
};

use super::content::{self, KeyTextStyle};
use crate::{DirtyRect, FontCache, GlassSurface, RectF};

const ONESHOT_DOT_RADIUS_PX: f32 = 3.0;
const ONESHOT_DOT_INSET_PX: f32 = 7.5;

fn is_function_key(key: &KeyDef) -> bool {
    !matches!(key.kind, KeyKind::Normal)
        || key.label.chars().count() > 1
        || matches!(key.label, "↑" | "↓" | "←" | "→")
}

fn key_colors(
    key: &KeyDef,
    state: KeyVisualState,
    palette: &ThemePalette,
) -> (Rgba8, Option<(Rgba8, f32)>, Rgba8, Rgba8, Option<Rgba8>) {
    let base_border = (palette.border.a() > 0).then_some((palette.border, BORDER_WIDTH_PX));
    let hover_border =
        (palette.border_hover.a() > 0).then_some((palette.border_hover, BORDER_WIDTH_PX));
    let shadow = (palette.text_shadow.a() > 0).then_some(palette.text_shadow);

    match state {
        KeyVisualState::Normal => {
            let fill = if is_function_key(key) {
                palette.surface_muted
            } else {
                palette.surface
            };
            (
                fill,
                base_border,
                palette.text_primary,
                palette.text_secondary,
                shadow,
            )
        }
        KeyVisualState::Hovered => (
            palette.surface_hover,
            hover_border,
            palette.text_primary,
            palette.text_secondary,
            shadow,
        ),
        KeyVisualState::Pressed => (
            palette.surface_pressed,
            hover_border,
            palette.text_primary,
            palette.text_secondary,
            shadow,
        ),
        KeyVisualState::OneShot | KeyVisualState::ToggleActive => (
            palette.surface_muted,
            Some((palette.accent, BORDER_WIDTH_PX.max(1.5))),
            palette.text_primary,
            palette.text_secondary,
            shadow,
        ),
        KeyVisualState::Locked => (
            palette.accent,
            Some((palette.accent, BORDER_WIDTH_PX)),
            palette.accent_text,
            palette.accent_text,
            None,
        ),
    }
}

/// Draws a single virtual keyboard keycap onto `surface.work`.
pub(super) fn draw_key_cap(
    surface: &mut GlassSurface,
    key: &KeyDef,
    rect: DirtyRect,
    state: KeyVisualState,
    modifiers: (bool, bool),
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let rf = RectF::new(
        rect.x as f32 + 0.5,
        rect.y as f32 + 0.5,
        (rect.width as f32 - 1.0).max(1.0),
        (rect.height as f32 - 1.0).max(1.0),
    );
    let (fill, stroke, text_color, sub_color, shadow) = key_colors(key, state, palette);
    surface.draw_rounded_rect(rf, KEY_RADIUS_PX, fill, stroke);

    if state == KeyVisualState::OneShot {
        let cx = rf.x + rf.width - ONESHOT_DOT_INSET_PX;
        let cy = rf.y + ONESHOT_DOT_INSET_PX;
        surface.draw_circle(cx, cy, ONESHOT_DOT_RADIUS_PX, palette.accent);
    }

    let style = KeyTextStyle {
        primary: text_color,
        secondary: sub_color,
        shadow,
    };
    content::draw_key_content(surface, key, rf, modifiers, style, fonts);
}
