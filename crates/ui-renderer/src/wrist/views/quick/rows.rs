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
    draw_quick_label(surface, fonts, palette, "画面サイズ", y);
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
    draw_quick_label(surface, fonts, palette, "キーボード", y);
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
        KeyboardSize::Minimum => "縮小",
        KeyboardSize::Compact => "標準",
        KeyboardSize::FullSize => "拡大",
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

pub(in super::super::super) fn draw_quick_row(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    row: usize,
) {
    let y = (QUICK_SETTINGS_ROW_Y_START + row as u32 * QUICK_SETTINGS_ROW_STRIDE) as f32;
    match row {
        0 => {
            draw_quick_label(surface, fonts, palette, "テーマ", y);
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
            draw_quick_label(surface, fonts, palette, "透明度を下げる", y);
            let v = if snap.reduce_transparency {
                "有効"
            } else {
                "無効"
            };
            draw_quick_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::ToggleReduceTransparency,
                v,
            );
        }
        2 => draw_diagonal_row(surface, snap, palette, fonts, y),
        3 => draw_keyboard_row(surface, snap, palette, fonts, y),
        4 => {
            draw_quick_label(surface, fonts, palette, "装着腕", y);
            let hand = match snap.wrist_hand {
                Hand::Left => "左",
                Hand::Right => "右",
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
            draw_quick_label(surface, fonts, palette, "VR入力ブロック", y);
            let v = if snap.block_vr_input {
                "有効"
            } else {
                "無効"
            };
            draw_quick_button(
                surface,
                snap,
                palette,
                fonts,
                WristButtonAction::ToggleBlockVrInput,
                v,
            );
        }
        _ => {}
    }
}
