use domain::{
    QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT,
    QUICK_SETTINGS_ROW_STRIDE, QUICK_SETTINGS_ROW_Y_START, ThemePalette, WristButtonAction,
    WristButtonDef, button_px_rect,
};

use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::super::WristRenderSnapshot;
use super::super::text::{self, StackStr};

mod rows;

pub(in super::super) use rows::draw_quick_row;

fn quick_def(action: WristButtonAction) -> Option<WristButtonDef> {
    QUICK_SETTINGS_BUTTONS
        .iter()
        .copied()
        .find(|d| d.action == action)
}

pub(in super::super) fn quick_row_rect(row: usize) -> (u32, u32, u32, u32) {
    let y = QUICK_SETTINGS_ROW_Y_START + row as u32 * QUICK_SETTINGS_ROW_STRIDE;
    (16, y, 480, QUICK_SETTINGS_ROW_HEIGHT)
}

pub(in super::super) fn quick_back_rect() -> (u32, u32, u32, u32) {
    quick_def(WristButtonAction::ToggleQuickSettings)
        .map(|d| button_px_rect(&d))
        .unwrap_or((16, 86, 140, 60))
}

fn draw_quick_label(
    surface: &mut GlassSurface,
    fonts: &mut FontCache,
    palette: &ThemePalette,
    label: &str,
    row_y: f32,
) {
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        22.0,
        label,
        32.0,
        row_y + 34.0,
        palette.text_primary,
        None,
    );
}

fn truncate_with_ellipsis<'a, const N: usize>(
    fonts: &mut FontCache,
    role: FontRole,
    px: f32,
    text: &'a str,
    max_width: f32,
    buf: &'a mut StackStr<N>,
) -> (&'a str, f32) {
    if !max_width.is_finite() || max_width <= 0.0 {
        return ("", 0.0);
    }
    let full_w = fonts.measure_text(role, px, text);
    if full_w <= max_width {
        return (text, full_w);
    }
    let ellipsis = "...";
    let ellipsis_w = fonts.measure_text(role, px, ellipsis);
    if ellipsis_w > max_width {
        return ("", 0.0);
    }
    let budget = max_width - ellipsis_w;
    let mut end = 0usize;
    for (idx, ch) in text.char_indices() {
        let next_end = idx + ch.len_utf8();
        if next_end + ellipsis.len() > N {
            break;
        }
        if fonts.measure_text(role, px, &text[..next_end]) > budget {
            break;
        }
        end = next_end;
    }
    buf.push_str(&text[..end]);
    buf.push_str(ellipsis);
    let out = buf.as_str();
    let final_w = fonts.measure_text(role, px, out);
    (out, final_w)
}

fn draw_quick_button(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    action: WristButtonAction,
    label: &str,
) {
    let Some(def) = quick_def(action) else {
        return;
    };
    let (x, y, w, h) = button_px_rect(&def);
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let hovered = snap.hovered == Some(action);
    let pressed = snap.pressed == Some(action);
    let fill = text::control_fill(pressed, hovered, palette);
    surface.draw_rounded_rect(RectF::new(fx, fy, fw, fh), 14.0, fill, None);
    let mut buf = StackStr::<80>::new();
    let max_w = (fw - 16.0).max(0.0);
    let (shown, width) =
        truncate_with_ellipsis(fonts, FontRole::UiMedium, 22.0, label, max_w, &mut buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        22.0,
        shown,
        fx + (fw - width) * 0.5,
        fy + 34.0,
        palette.text_primary,
        None,
    );
}

pub(in super::super) fn draw_quick_back(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let action = WristButtonAction::ToggleQuickSettings;
    let Some(def) = quick_def(action) else {
        return;
    };
    let (x, y, w, h) = button_px_rect(&def);
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let hovered = snap.hovered == Some(action);
    let pressed = snap.pressed == Some(action);
    let fill = if hovered || pressed {
        text::control_fill(pressed, hovered, palette)
    } else {
        palette.surface_muted
    };
    surface.draw_rounded_rect(RectF::new(fx, fy, fw, fh), 14.0, fill, None);
    surface.draw_icon(
        IconId::ArrowLeft,
        fx + 12.0,
        fy + 16.0,
        28.0,
        2.2,
        palette.text_primary,
    );
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        22.0,
        &crate::i18n::strings(snap.language).back,
        fx + 46.0,
        fy + 38.0,
        palette.text_primary,
        None,
    );
}

pub(in super::super) fn draw_quick_settings(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    draw_quick_back(surface, snap, palette, fonts);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        26.0,
        &crate::i18n::strings(snap.language).settings_title,
        224.0,
        124.0,
        palette.text_primary,
        None,
    );
    for row in 0..QUICK_SETTINGS_ROW_COUNT {
        draw_quick_row(surface, snap, palette, fonts, row);
    }
}
