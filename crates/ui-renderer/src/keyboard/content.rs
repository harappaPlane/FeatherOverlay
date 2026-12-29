use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};
use domain::{KeyDef, KeyKind, Rgba8};

pub(super) struct KeyTextStyle {
    pub primary: Rgba8,
    pub secondary: Rgba8,
    pub shadow: Option<Rgba8>,
}

struct LabelSpec {
    primary: &'static str,
    secondary: Option<&'static str>,
}

fn display_label(raw: &'static str) -> &'static str {
    match raw {
        "かな" => "Kana",
        "¥" => "\\",
        _ => raw,
    }
}

fn icon_for_key(key: &KeyDef) -> Option<IconId> {
    match key.kind {
        KeyKind::CloseKeyboard => Some(IconId::Close),
        KeyKind::ShortcutCopy => Some(IconId::Copy),
        KeyKind::ShortcutPaste => Some(IconId::Paste),
        _ if key.scancode == 0x5D && key.extended => Some(IconId::Menu),
        _ => None,
    }
}

fn draw_key_icon(surface: &mut GlassSurface, rf: RectF, icon: IconId, color: Rgba8) {
    let size = (rf.height * 0.46)
        .clamp(14.0, 22.0)
        .min((rf.width - 8.0).max(10.0));
    let x = rf.x + (rf.width - size) * 0.5;
    let y = rf.y + (rf.height - size) * 0.5;
    let stroke_width = (size / 10.0).clamp(1.5, 2.2);
    surface.draw_icon(icon, x, y, size, stroke_width, color);
}

fn label_spec(
    raw_label: &'static str,
    raw_shift: &'static str,
    shift_active: bool,
    caps_active: bool,
) -> LabelSpec {
    let is_alpha = raw_label.len() == 1
        && raw_label.as_bytes()[0].is_ascii_lowercase()
        && raw_shift.len() == 1
        && raw_shift.as_bytes()[0].is_ascii_uppercase();
    if is_alpha {
        let upper = shift_active ^ caps_active;
        return LabelSpec {
            primary: if upper { raw_shift } else { raw_label },
            secondary: None,
        };
    }
    if !raw_shift.is_empty() && raw_shift != raw_label {
        let (primary, secondary) = if shift_active {
            (raw_shift, raw_label)
        } else {
            (raw_label, raw_shift)
        };
        return LabelSpec {
            primary,
            secondary: Some(secondary),
        };
    }
    LabelSpec {
        primary: raw_label,
        secondary: None,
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

pub(super) fn draw_key_content(
    surface: &mut GlassSurface,
    key: &KeyDef,
    rf: RectF,
    modifiers: (bool, bool),
    style: KeyTextStyle,
    fonts: &mut FontCache,
) {
    if let Some(icon) = icon_for_key(key) {
        draw_key_icon(surface, rf, icon, style.primary);
        return;
    }
    let (shift_active, caps_active) = modifiers;
    let raw_label = display_label(key.label);
    let raw_shift = display_label(key.shift_label);
    let spec = label_spec(raw_label, raw_shift, shift_active, caps_active);

    let main_px = label_font_px(spec.primary, rf.height);
    let main_w = fonts.measure_text(FontRole::UiMedium, main_px, spec.primary);
    let main_x = rf.x + (rf.width - main_w) * 0.5;
    let main_baseline = if spec.secondary.is_some() {
        rf.y + rf.height * 0.72
    } else {
        rf.y + rf.height * 0.5 + main_px * 0.34
    };
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        main_px,
        spec.primary,
        main_x,
        main_baseline,
        style.primary,
        style.shadow,
    );

    if let Some(sub) = spec.secondary {
        let sub_px = (main_px * 0.72).clamp(9.5, 11.5);
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            sub_px,
            sub,
            rf.x + 6.0,
            rf.y + sub_px + 4.0,
            style.secondary,
            None,
        );
    }
}
