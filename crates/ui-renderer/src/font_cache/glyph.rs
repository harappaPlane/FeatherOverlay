use domain::Rgba8;
use fontdue::Metrics;
use tiny_skia::Pixmap;

pub(super) struct CachedGlyph {
    pub(super) metrics: Metrics,
    pub(super) bitmap: Vec<u8>,
}

pub(super) fn composite_glyph(
    pixmap: &mut Pixmap,
    glyph: &CachedGlyph,
    pen_x: f32,
    baseline_y: f32,
    color: Rgba8,
) {
    let (gw, gh) = (glyph.metrics.width, glyph.metrics.height);
    if gw == 0 || gh == 0 || glyph.bitmap.len() < gw * gh || color.a() == 0 {
        return;
    }
    let dst_w = i64::from(pixmap.width());
    let dst_h = i64::from(pixmap.height());
    let gh_i = i64::try_from(gh).unwrap_or(i64::MAX);
    let gx = (pen_x.round() as i64).saturating_add(i64::from(glyph.metrics.xmin));
    let gy = (baseline_y.round() as i64)
        .saturating_sub(i64::from(glyph.metrics.ymin).saturating_add(gh_i));
    let src_a = u32::from(color.a());
    let data = pixmap.data_mut();
    for row in 0..gh {
        let py = gy.saturating_add(row as i64);
        if py < 0 || py >= dst_h {
            continue;
        }
        for col in 0..gw {
            let px = gx.saturating_add(col as i64);
            if px < 0 || px >= dst_w {
                continue;
            }
            let cov = u32::from(glyph.bitmap[row * gw + col]);
            if cov == 0 {
                continue;
            }
            let sa = (src_a * cov + 127) / 255;
            if sa == 0 {
                continue;
            }
            let idx = ((py as usize) * (dst_w as usize) + (px as usize)) * 4;
            let dst = &mut data[idx..idx + 4];
            blend_premultiplied_source_over(dst, color, sa);
        }
    }
}

fn blend_premultiplied_source_over(dst: &mut [u8], color: Rgba8, sa: u32) {
    let inv = 255 - sa;
    let sr = (u32::from(color.r()) * sa + 127) / 255;
    let sg = (u32::from(color.g()) * sa + 127) / 255;
    let sb = (u32::from(color.b()) * sa + 127) / 255;
    let out_a = (sa + (u32::from(dst[3]) * inv + 127) / 255).min(255);
    let out_r = (sr + (u32::from(dst[0]) * inv + 127) / 255).min(out_a);
    let out_g = (sg + (u32::from(dst[1]) * inv + 127) / 255).min(out_a);
    let out_b = (sb + (u32::from(dst[2]) * inv + 127) / 255).min(out_a);
    dst[0] = out_r as u8;
    dst[1] = out_g as u8;
    dst[2] = out_b as u8;
    dst[3] = out_a as u8;
}
