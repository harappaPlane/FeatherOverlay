mod font;

use domain::{KeyDef, KeyVisualState};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use crate::keyboard_renderer::DirtyRect;

pub use font::{GLYPH_HEIGHT, GLYPH_WIDTH, glyph_rows};

const GLYPH_GAP: usize = 1;

/// Maps Japanese special key labels into crisp, distinct bitmap-renderable labels.
#[must_use]
pub fn display_label(raw: &str) -> &str {
    match raw {
        "半/全" => "IME",
        "無変換" => "MHEN",
        "変換" => "HENK",
        "かな" => "KANA",
        other => other,
    }
}

/// Computes the logical bitmap width (in 5x7 font cells) of `text`.
#[must_use]
fn text_logical_width(text: &str) -> usize {
    let count = text.chars().count();
    if count == 0 {
        0
    } else {
        count * (GLYPH_WIDTH + GLYPH_GAP) - GLYPH_GAP
    }
}

/// Computes a uniform pixel scale fitting `text` inside `(avail_w, avail_h)`, capped at `max_scale`.
#[must_use]
fn fit_scale(text: &str, avail_w: f32, avail_h: f32, max_scale: f32) -> f32 {
    let lw = text_logical_width(text);
    if lw == 0 || avail_w <= 0.0 || avail_h <= 0.0 {
        return 0.0;
    }
    let sx = avail_w / lw as f32;
    let sy = avail_h / GLYPH_HEIGHT as f32;
    sx.min(sy).min(max_scale).max(0.75)
}

/// Renders `text` with the embedded 5x7 bitmap font at `(x0, y0)` with pixel scale `scale`.
pub fn draw_text(pixmap: &mut Pixmap, text: &str, x0: f32, y0: f32, scale: f32, color: Color) {
    if text.is_empty() || !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let mut pb = PathBuilder::new();
    let step = (GLYPH_WIDTH + GLYPH_GAP) as f32;
    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_rows(ch);
        let gx = x0 + (ci as f32) * step * scale;
        for (ry, &bits) in rows.iter().enumerate() {
            if bits == 0 {
                continue;
            }
            let py0 = y0 + (ry as f32) * scale;
            let py1 = y0 + ((ry + 1) as f32) * scale;
            let ph = (py1 - py0).max(0.5);
            for cx in 0..GLYPH_WIDTH {
                if (bits >> (GLYPH_WIDTH - 1 - cx)) & 1 != 0 {
                    let px0 = gx + (cx as f32) * scale;
                    let px1 = gx + ((cx + 1) as f32) * scale;
                    if let Some(r) = Rect::from_xywh(px0, py0, (px1 - px0).max(0.5), ph) {
                        pb.push_rect(r);
                    }
                }
            }
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// Renders a key's primary label and optional top-right secondary shift label inside `cap_rect`.
pub fn draw_key_labels(
    pixmap: &mut Pixmap,
    cap_rect: Rect,
    label: &str,
    shift_label: &str,
    color: Color,
) {
    let main_text = display_label(label);
    let has_shift = !shift_label.is_empty() && shift_label != label;
    let rx = cap_rect.x();
    let ry = cap_rect.y();
    let rw = cap_rect.width();
    let rh = cap_rect.height();
    let pad_x = 4.0_f32;
    let pad_y = 4.0_f32;

    if has_shift {
        let shift_text = display_label(shift_label);
        let s_scale = fit_scale(shift_text, rw * 0.45, rh * 0.24, 1.5);
        let s_w = text_logical_width(shift_text) as f32 * s_scale;
        let sx = rx + rw - pad_x - s_w;
        let sy = ry + pad_y;
        let sub_color =
            Color::from_rgba(color.red(), color.green(), color.blue(), 0.72).unwrap_or(color);
        draw_text(pixmap, shift_text, sx, sy, s_scale, sub_color);
    }

    let is_single = main_text.chars().count() == 1;
    let max_scale = if is_single { 3.0 } else { 2.2 };
    let avail_w = (rw - pad_x * 2.0).max(1.0);
    let avail_h = if has_shift { rh * 0.48 } else { rh * 0.45 };
    let m_scale = fit_scale(main_text, avail_w, avail_h, max_scale);
    let m_w = text_logical_width(main_text) as f32 * m_scale;
    let m_h = GLYPH_HEIGHT as f32 * m_scale;
    let mx = rx + (rw - m_w) * 0.5;
    let y_bias = if has_shift { rh * 0.10 } else { 0.0 };
    let my = ry + (rh - m_h) * 0.5 + y_bias;
    draw_text(pixmap, main_text, mx, my, m_scale, color);
}

/// Draws a single keycap background, border, and 5x7 glyph labels into `pixmap`.
pub(crate) fn draw_key_cap(
    pixmap: &mut Pixmap,
    key: &KeyDef,
    rect: DirtyRect,
    state: KeyVisualState,
) {
    let (fill_color, border_color, accent_color) = colors_for_state(state);
    let pad = 2.0_f32;
    let rx = rect.x as f32 + pad;
    let ry = rect.y as f32 + pad;
    let rw = (rect.width as f32 - pad * 2.0).max(1.0);
    let rh = (rect.height as f32 - pad * 2.0).max(1.0);

    if let Some(bg_rect) = Rect::from_xywh(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
    ) {
        let mut bg_paint = Paint::default();
        bg_paint.set_color(Color::from_rgba8(24, 26, 32, 245));
        pixmap.fill_rect(bg_rect, &bg_paint, Transform::identity(), None);
    }

    if let Some(cap_rect) = Rect::from_xywh(rx, ry, rw, rh) {
        let mut fill_paint = Paint::default();
        fill_paint.set_color(fill_color);
        pixmap.fill_rect(cap_rect, &fill_paint, Transform::identity(), None);

        let mut pb = PathBuilder::new();
        pb.push_rect(cap_rect);
        if let Some(path) = pb.finish() {
            let mut stroke_paint = Paint::default();
            stroke_paint.set_color(border_color);
            let stroke = Stroke {
                width: 1.5,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
        }
        draw_key_labels(pixmap, cap_rect, key.label, key.shift_label, accent_color);
    }
}

fn colors_for_state(state: KeyVisualState) -> (Color, Color, Color) {
    let rgba = |r, g, b| Color::from_rgba8(r, g, b, 255);
    match state {
        KeyVisualState::Normal => (rgba(43, 47, 58), rgba(74, 80, 96), rgba(215, 222, 235)),
        KeyVisualState::Hovered => (rgba(61, 74, 99), rgba(120, 155, 220), rgba(240, 245, 255)),
        KeyVisualState::Pressed => (rgba(46, 124, 246), rgba(160, 205, 255), rgba(255, 255, 255)),
        KeyVisualState::OneShot => (rgba(217, 138, 26), rgba(255, 200, 90), rgba(255, 250, 235)),
        KeyVisualState::Locked => (rgba(31, 163, 107), rgba(110, 235, 175), rgba(245, 255, 250)),
    }
}
