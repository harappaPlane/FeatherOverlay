use domain::{
    Hand, KeyboardLayoutKind, KeyboardSize, QUICK_SETTINGS_ROW_STRIDE, QUICK_SETTINGS_ROW_Y_START,
    ThemePalette, WristButtonAction,
};

use crate::{FontCache, FontRole, GlassSurface};

use super::super::super::WristRenderSnapshot;
use super::super::super::text::{self, StackStr};
use super::{draw_quick_button, draw_quick_label};

fn draw_diagonal_row(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    y: f32,
) {
    let s = crate::i18n::strings(snap.language);
    draw_quick_label(surface, fonts, palette, &s.quick_screen_size, y);
    draw_quick_button(
        surface,
        snap,
        palette,
        fonts,
        WristButtonAction::AdjustDiagonal(-1),
        "-",
    );
    draw_quick_button(
        surface,
        snap,
        palette,
        fonts,
        WristButtonAction::AdjustDiagonal(1),
        "+",
    );
    let mut buf = StackStr::<16>::new();
    let val = text::format_diagonal(snap.diagonal_meters, &mut buf);
    let width = fonts.measure_text(FontRole::UiRegular, 18.0, val);
    surface.draw_text(
        fonts,
        FontRole::UiRegular,
        18.0,
        val,
        366.0 - width * 0.5,
        y + 34.0,
        palette.text_secondary,
        None,
    );
}

fn draw_keyboard_row(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    y: f32,
) {
    let s = crate::i18n::strings(snap.language);
    draw_quick_label(surface, fonts, palette, &s.quick_keyboard, y);
    let layout = match snap.keyboard_layout {
        KeyboardLayoutKind::Jis => "JIS",
        KeyboardLayoutKind::Us => "US",
    };
    draw_quick_button(
        surface,
        snap,
        palette,
        fonts,
        WristButtonAction::ToggleKeyboardLayout,
        layout,
    );
    let size = match snap.keyboard_size {
        KeyboardSize::Minimum => s.kb_size_min.as_str(),
        KeyboardSize::Compact => s.kb_size_compact.as_str(),
        KeyboardSize::FullSize => s.kb_size_full.as_str(),
    };
    draw_quick_button(
        surface,
        snap,
        palette,
        fonts,
        WristButtonAction::CycleKeyboardSize,
        size,
    );
}

fn draw_toggle_button(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    action: WristButtonAction,
    on: bool,
) {
    let s = crate::i18n::strings(snap.language);
    let value = if on { &s.state_on } else { &s.state_off };
    draw_quick_button(surface, snap, palette, fonts, action, value);
}

pub(in super::super::super) fn draw_quick_row(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    row: usize,
) {
    let y = (QUICK_SETTINGS_ROW_Y_START + row as u32 * QUICK_SETTINGS_ROW_STRIDE) as f32;
    let s = crate::i18n::strings(snap.language);
    match row {
        0 => {
            draw_quick_label(surface, fonts, palette, &s.quick_theme, y);
            draw_quick_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::CycleTheme,
                snap.theme_name.as_str(),
            );
        }
        1 => {
            draw_quick_label(surface, fonts, palette, &s.quick_reduce_transparency, y);
            draw_toggle_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::ToggleReduceTransparency,
                snap.reduce_transparency,
            );
        }
        2 => draw_diagonal_row(surface, snap, palette, fonts, y),
        3 => draw_keyboard_row(surface, snap, palette, fonts, y),
        4 => {
            draw_quick_label(surface, fonts, palette, &s.quick_wrist_hand, y);
            let hand = match snap.wrist_hand {
                Hand::Left => &s.hand_left,
                Hand::Right => &s.hand_right,
            };
            draw_quick_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::ToggleWristHand,
                hand,
            );
        }
        5 => {
            draw_quick_label(surface, fonts, palette, &s.quick_block_vr_input, y);
            draw_toggle_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::ToggleBlockVrInput,
                snap.block_vr_input,
            );
        }
        6 => {
            draw_quick_label(surface, fonts, palette, &s.quick_language, y);
            draw_quick_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::ToggleLanguage,
                &s.language_label,
            );
        }
        _ => {}
    }
}
