mod common;

use common::wrist_support::{clock, pixel, render_frame, snapshot};
use common::{palette_with, premul_ok};
use domain::{DeviceBattery, Rgba8, ThemePalette, WristView, battery_detail_row_rect};
use ui_renderer::{FontCache, GlassSurface, RectF, WristRenderer};

fn render_battery_level(level: f32, palette: &ThemePalette, fonts: &mut FontCache) -> Vec<u8> {
    let mut snap = snapshot(WristView::BatteryDetail, clock(12, 34));
    snap.batteries[0] = DeviceBattery {
        present: true,
        level,
        is_charging: false,
    };
    let mut renderer = WristRenderer::new();
    render_frame(&mut renderer, &snap, palette, fonts).0
}

fn rgba(px: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

#[test]
fn low_battery_bar_is_visible_and_clipped_inside_rounded_track() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let base = render_battery_level(0.0, &palette, &mut fonts);
    let (_, row_y, _, _) = battery_detail_row_rect(0).expect("row 0 rect");
    let (tx, ty, tw, th) = (170_u32, row_y + 19, 190_u32, 14_u32);

    for level in [0.01_f32, 0.05, 0.07, 0.50] {
        let frame = render_battery_level(level, &palette, &mut fonts);
        assert!(premul_ok(&frame), "level {level}: premultiplied");
        let mut changed_in_track = 0usize;
        for y in ty..ty + th {
            for x in tx..tx + tw {
                if pixel(&frame, x, y) != pixel(&base, x, y) {
                    changed_in_track += 1;
                }
            }
        }
        assert!(
            changed_in_track > 0,
            "level {level}: fill bar not visible inside track"
        );
        for (x, y) in [(tx, ty), (tx, ty + th - 1)] {
            assert_eq!(
                pixel(&frame, x, y),
                pixel(&base, x, y),
                "level {level}: fill leaked outside rounded track corner ({x},{y})"
            );
        }
    }
}

#[test]
fn glass_panel_border_is_inset_and_visible_on_all_themes() {
    for theme in ["charcoal", "paper", "stone", "midnight"] {
        let palette = palette_with(theme, false, 1.0);
        let mut surface = GlassSurface::new(200, 100).expect("200x100 surface");
        surface.draw_base_glass_panel(RectF::new(0.0, 0.0, 200.0, 100.0), 16.0, &palette);
        let px = surface.base_pixels_rgba_pm();
        assert!(premul_ok(px), "{theme}: premultiplied");
        for (x, y) in [(100, 0), (100, 99), (0, 50), (199, 50)] {
            let alpha = pixel_from_slice(px, 200, x, y);
            assert!(alpha > 0, "{theme}: border pixel ({x},{y}) is transparent");
        }
    }
}

fn pixel_from_slice(px: &[u8], width: u32, x: u32, y: u32) -> u8 {
    px[((y * width + x) * 4 + 3) as usize]
}

#[test]
fn glass_panel_sheen_is_not_double_masked_and_corners_stay_clear() {
    let base = palette_with("charcoal", false, 1.0);
    let clear = Rgba8::new(0, 0, 0, 0);
    let white = Rgba8::new(255, 255, 255, 255);
    let palette = ThemePalette {
        panel_bg: clear,
        glass_sheen_top: white,
        glass_sheen_bottom: white,
        glass_edge_top: clear,
        glass_edge_bottom: clear,
        border: clear,
        ..base
    };
    let mut surface = GlassSurface::new(200, 100).expect("200x100 surface");
    surface.draw_base_glass_panel(RectF::new(0.0, 0.0, 200.0, 100.0), 16.0, &palette);
    let px = surface.base_pixels_rgba_pm();
    assert!(premul_ok(px), "white sheen panel must stay premultiplied");
    for (x, y) in [(0, 0), (199, 0), (0, 99), (199, 99)] {
        assert_eq!(
            rgba(px, 200, x, y),
            [0, 0, 0, 0],
            "corner ({x},{y}) must remain transparent"
        );
    }
    assert_eq!(
        rgba(px, 200, 100, 50),
        [255, 255, 255, 255],
        "center sheen must be full white without double masking"
    );
}
