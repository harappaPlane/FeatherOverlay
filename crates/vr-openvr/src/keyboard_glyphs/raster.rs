use tiny_skia::{Color, Pixmap};

use super::GLYPH_GAP;
use super::font::{GLYPH_WIDTH, glyph_rows};

/// Renders `text` with the embedded 5x7 bitmap font at `(x0, y0)` with pixel scale `scale`.
pub fn draw_text(pixmap: &mut Pixmap, text: &str, x0: f32, y0: f32, scale: f32, color: Color) {
    if text.is_empty() || !scale.is_finite() || scale <= 0.0 || !x0.is_finite() || !y0.is_finite() {
        return;
    }
    let s = scale.round().clamp(1.0, 256.0) as i64;
    let origin_x = x0.round() as i64;
    let origin_y = y0.round() as i64;
    let c = color.to_color_u8().premultiply();
    let src = [c.red(), c.green(), c.blue(), c.alpha()];
    let width = i64::from(pixmap.width());
    let height = i64::from(pixmap.height());
    let stride = width * 4;
    let data = pixmap.data_mut();
    let step = (GLYPH_WIDTH + GLYPH_GAP) as i64 * s;

    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_rows(ch);
        let gx = origin_x.saturating_add((ci as i64).saturating_mul(step));
        for (ry, &bits) in rows.iter().enumerate() {
            if bits == 0 {
                continue;
            }
            let py0 = origin_y.saturating_add((ry as i64) * s);
            let py1 = py0.saturating_add(s);
            let cy0 = py0.max(0);
            let cy1 = py1.min(height);
            if cy0 >= cy1 {
                continue;
            }
            for cx in 0..GLYPH_WIDTH {
                if (bits >> (GLYPH_WIDTH - 1 - cx)) & 1 == 0 {
                    continue;
                }
                let px0 = gx.saturating_add((cx as i64) * s);
                let px1 = px0.saturating_add(s);
                let cx0 = px0.max(0);
                let cx1 = px1.min(width);
                if cx0 >= cx1 {
                    continue;
                }
                for py in cy0..cy1 {
                    let row_offset = (py * stride) as usize;
                    for px in cx0..cx1 {
                        let off = row_offset + (px * 4) as usize;
                        blend_pixel(data, off, src);
                    }
                }
            }
        }
    }
}

fn blend_pixel(data: &mut [u8], off: usize, src: [u8; 4]) {
    let alpha = src[3];
    if alpha == 0 {
        return;
    }
    if alpha == 255 {
        data[off..off + 4].copy_from_slice(&src);
        return;
    }
    let inv = u32::from(255 - alpha);
    for i in 0..4 {
        let dst = u32::from(data[off + i]);
        let blended = u32::from(src[i]) + (dst * inv + 127) / 255;
        data[off + i] = blended.min(255) as u8;
    }
}
