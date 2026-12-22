use domain::{
    BORDER_WIDTH_PX, KEY_RADIUS_PX, KeyDef, KeyKind, KeyVisualState, Rgba8, ThemePalette,
};

use crate::{DirtyRect, FontCache, FontRole, GlassSurface, RectF};

const ONESHOT_DOT_RADIUS_PX: f32 = 3.0;
const ONESHOT_DOT_INSET_PX: f32 = 7.5;

fn is_function_key(key: &KeyDef) -> bool {
    !matches!(key.kind, KeyKind::Normal)
        || key.label.chars().count() > 1
        || matches!(key.label, "↑" | "↓" | "←" | "→")
}

fn display_label(raw: &'static str) -> &'static str {
    match raw {
        "かな" => "Kana",
        "¥" => "\\",
        _ => raw,
    }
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
        KeyVisualState::OneShot => (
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

fn label_font_px(text: &str, key_h: f32) -> f32 {
    let base: f32 = match text.chars().count() {
        0..=1 => 16.0,
        2..=3 => 13.5,
        4..=5 => 12.0,
        _ => 11.0,
    };
    base.min((key_h * 0.42).max(10.0))
}

/// Draws a single virtual keyboard keycap onto `surface.work`.
pub(super) fn draw_key_cap(
    surface: &mut GlassSurface,
    key: &KeyDef,
    rect: DirtyRect,
    state: KeyVisualState,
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

    let raw_label = display_label(key.label);
    let raw_shift = display_label(key.shift_label);
    let is_alpha = raw_label.len() == 1
        && raw_label.as_bytes()[0].is_ascii_lowercase()
        && raw_shift.len() == 1
        && raw_shift.as_bytes()[0].is_ascii_uppercase();

    let primary = if is_alpha { raw_shift } else { raw_label };
    let show_sub = !is_alpha && !raw_shift.is_empty() && raw_shift != raw_label;

    let main_px = label_font_px(primary, rf.height);
    let main_w = fonts.measure_text(FontRole::UiMedium, main_px, primary);
    let main_x = rf.x + (rf.width - main_w) * 0.5;
    let main_baseline = if show_sub {
        rf.y + rf.height * 0.72
    } else {
        rf.y + rf.height * 0.5 + main_px * 0.34
    };
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        main_px,
        primary,
        main_x,
        main_baseline,
        text_color,
        shadow,
    );

    if show_sub {
        let sub_px = (main_px * 0.72).clamp(9.5, 11.5);
        let sub_x = rf.x + 6.0;
        let sub_y = rf.y + sub_px + 4.0;
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            sub_px,
            raw_shift,
            sub_x,
            sub_y,
            sub_color,
            None,
        );
    }
}
