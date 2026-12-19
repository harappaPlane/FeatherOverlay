use domain::desktop_bar::picker_row_rect;
use domain::{
    DesktopBarAction, MAX_MONITORS, PICKER_ROW_HEIGHT, PICKER_ROW_STRIDE, PICKER_U_MAX,
    PICKER_U_MIN, PICKER_V_START,
};
use tiny_skia::{Color, Pixmap};

use super::DesktopBarSnapshot;
use super::draw::{H, W, fill_rect, rect_px, stroke_rect};
use crate::wrist_ui::glyphs::draw_text;

pub(super) fn draw_picker(pixmap: &mut Pixmap, snapshot: &DesktopBarSnapshot) {
    let count = snapshot.monitor_count.min(MAX_MONITORS);
    if count == 0 {
        return;
    }
    let panel_x = PICKER_U_MIN * W;
    let panel_w = (PICKER_U_MAX - PICKER_U_MIN) * W;
    let top = PICKER_V_START * H;
    let bottom = (PICKER_V_START + (count - 1) as f32 * PICKER_ROW_STRIDE + PICKER_ROW_HEIGHT) * H;
    let pad = 6.0;
    fill_rect(
        pixmap,
        panel_x - pad,
        top - pad,
        panel_w + pad * 2.0,
        bottom - top + pad * 2.0,
        Color::from_rgba8(18, 22, 32, 246),
    );
    stroke_rect(
        pixmap,
        panel_x - pad,
        top - pad,
        panel_w + pad * 2.0,
        bottom - top + pad * 2.0,
        Color::from_rgba8(76, 94, 126, 255),
    );

    for idx in 0..count {
        let Some(bounds) = picker_row_rect(idx) else {
            continue;
        };
        let (rx, ry, rw, rh) = rect_px(bounds);
        let current = idx == snapshot.current_monitor_idx;
        let hovered = snapshot.hovered == Some(DesktopBarAction::SelectMonitor(idx));
        let pressed = snapshot.pressed == Some(DesktopBarAction::SelectMonitor(idx));
        let (fill, border, text_color) = row_palette(current, hovered, pressed);
        fill_rect(pixmap, rx, ry, rw, rh, fill);
        stroke_rect(pixmap, rx, ry, rw, rh, border);
        if current {
            fill_rect(
                pixmap,
                rx,
                ry,
                (rw * 0.04).max(5.0),
                rh,
                Color::from_rgba8(86, 172, 255, 255),
            );
        }
        let (mw, mh) = snapshot.monitor_sizes[idx];
        let label = format!("#{} {}X{}", idx + 1, mw, mh);
        let scale = 2.0;
        draw_text(
            pixmap,
            &label,
            rx + 14.0,
            ry + (rh - 7.0 * scale) * 0.5,
            scale,
            text_color,
        );
    }
}

fn row_palette(current: bool, hovered: bool, pressed: bool) -> (Color, Color, Color) {
    if pressed {
        (
            Color::from_rgba8(52, 122, 230, 255),
            Color::from_rgba8(190, 220, 255, 255),
            Color::from_rgba8(255, 255, 255, 255),
        )
    } else if hovered {
        (
            Color::from_rgba8(58, 78, 112, 255),
            Color::from_rgba8(140, 170, 220, 255),
            Color::from_rgba8(245, 248, 255, 255),
        )
    } else if current {
        (
            Color::from_rgba8(36, 78, 126, 255),
            Color::from_rgba8(96, 160, 232, 255),
            Color::from_rgba8(238, 246, 255, 255),
        )
    } else {
        (
            Color::from_rgba8(32, 38, 52, 255),
            Color::from_rgba8(70, 82, 104, 255),
            Color::from_rgba8(214, 224, 240, 255),
        )
    }
}
