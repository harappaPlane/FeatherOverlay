use crate::common;
use common::frame_support::{changed_in, changed_outside, pixel as rgba};
use common::{palette_with, premul_ok};
use domain::{
    DeviceBattery, MAX_TRACKED_DEVICES, Rgba8, ThemePalette, WRIST_BATTERY_TEX_HEIGHT,
    WRIST_BATTERY_TEX_WIDTH,
};
use ui_renderer::{
    DirtyRect, FontCache, GlassSurface, RectF, WristBatteryRenderSnapshot, WristBatteryRenderer,
};
const TILE_RECT: (u32, u32, u32, u32) = (20, 18, 176, 120);
fn render_battery_tile(
    level: Option<f32>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    if let Some(level) = level {
        batteries[0] = DeviceBattery {
            present: true,
            level,
            is_charging: false,
        };
    }
    let snap = WristBatteryRenderSnapshot {
        batteries,
        scroll_row: 0,
        language: domain::Language::Ja,
    };
    let mut renderer = WristBatteryRenderer::new();
    let out = renderer.render(&snap, palette, fonts);
    assert_eq!(
        (out.width, out.height),
        (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT)
    );
    assert!(
        premul_ok(out.pixels_rgba_pm),
        "level {level:?}: premultiplied"
    );
    out.pixels_rgba_pm.to_vec()
}
#[test]
fn low_battery_tile_is_visible_and_clipped_inside_rounded_tile() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let base = render_battery_tile(None, &palette, &mut fonts);
    let w = WRIST_BATTERY_TEX_WIDTH;
    for level in [0.01_f32, 0.05, 0.07, 0.50] {
        let frame = render_battery_tile(Some(level), &palette, &mut fonts);
        assert!(
            changed_in(&base, &frame, w, TILE_RECT) > 0,
            "level {level}: battery tile not drawn"
        );
        assert_eq!(
            changed_outside(
                &base,
                &frame,
                w,
                WRIST_BATTERY_TEX_HEIGHT,
                (19, 17, 178, 122)
            ),
            0,
            "level {level}: battery tile leaked outside tile bounds"
        );
        for (x, y) in [(20, 18), (195, 18), (20, 137), (195, 137)] {
            assert_eq!(
                rgba(&frame, w, x, y),
                rgba(&base, w, x, y),
                "level {level}: tile leaked outside rounded corner ({x},{y})"
            );
        }
    }
    let one = render_battery_tile(Some(0.01), &palette, &mut fonts);
    let fifty = render_battery_tile(Some(0.50), &palette, &mut fonts);
    assert!(changed_in(&one, &fifty, w, TILE_RECT) > 0);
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
            let alpha = alpha_at(px, 200, x, y);
            assert!(alpha > 0, "{theme}: border pixel ({x},{y}) is transparent");
        }
    }
}
fn alpha_at(px: &[u8], width: u32, x: u32, y: u32) -> u8 {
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
fn border_only_pixels(w: u32, h: u32, rect: RectF, radius: f32) -> Vec<u8> {
    let clear = Rgba8::new(0, 0, 0, 0);
    let palette = ThemePalette {
        panel_bg: clear,
        glass_sheen_top: clear,
        glass_sheen_bottom: clear,
        glass_edge_top: clear,
        glass_edge_bottom: clear,
        border: Rgba8::new(255, 255, 255, 255),
        ..palette_with("charcoal", false, 1.0)
    };
    let mut surface = GlassSurface::new(w, h).expect("surface");
    surface.draw_base_glass_panel(rect, radius, &palette);
    let px = surface.base_pixels_rgba_pm().to_vec();
    assert!(premul_ok(&px), "border-only output must stay premultiplied");
    px
}
#[test]
fn inset_border_outer_edges_are_opaque_and_one_pixel_inside_is_clear() {
    let px = border_only_pixels(200, 100, RectF::new(0.0, 0.0, 200.0, 100.0), 16.0);
    for (x, y) in [(100, 0), (100, 99), (0, 50), (199, 50)] {
        assert_eq!(alpha_at(&px, 200, x, y), 255, "outer ({x},{y})");
    }
    for (x, y) in [(100, 1), (100, 98), (1, 50), (198, 50)] {
        assert_eq!(alpha_at(&px, 200, x, y), 0, "inner ({x},{y})");
    }
}
#[test]
fn inset_border_offset_rect_hits_only_single_pixel_ring() {
    let px = border_only_pixels(60, 40, RectF::new(10.0, 10.0, 40.0, 20.0), 6.0);
    for (x, y) in [(9, 20), (50, 20), (30, 9), (30, 30)] {
        assert_eq!(alpha_at(&px, 60, x, y), 0, "off-ring ({x},{y})");
    }
    for (x, y) in [(11, 20), (48, 20), (30, 11), (30, 28)] {
        assert_eq!(alpha_at(&px, 60, x, y), 0, "off-ring ({x},{y})");
    }
    for (x, y) in [(10, 20), (49, 20), (30, 10), (30, 29)] {
        assert_eq!(alpha_at(&px, 60, x, y), 255, "ring ({x},{y})");
    }
}
#[test]
fn inset_border_corner_radius_changes_corner_pixels() {
    let rect = RectF::new(10.0, 10.0, 40.0, 20.0);
    let small = border_only_pixels(60, 40, rect, 6.0);
    let large = border_only_pixels(60, 40, rect, 12.0);
    let differs =
        (10..30).any(|y| (10..50).any(|x| rgba(&small, 60, x, y) != rgba(&large, 60, x, y)));
    assert!(differs, "corner radius must change corner-region pixels");
    let mut expected = GlassSurface::new(60, 40).expect("surface");
    expected.draw_rounded_rect(
        RectF::new(10.5, 10.5, 39.0, 19.0),
        5.5,
        Rgba8::new(0, 0, 0, 0),
        Some((Rgba8::new(255, 255, 255, 255), 1.0)),
    );
    let out = expected.output(DirtyRect::full(60, 40));
    assert_eq!(
        small.as_slice(),
        out.pixels_rgba_pm,
        "radius 6 inset geometry"
    );
}
#[test]
fn inset_border_thin_rectangles_stay_premultiplied_and_visible() {
    for (w, h, target, side) in [(1.0, 10.0, (4, 8), (3, 8)), (10.0, 1.0, (8, 4), (8, 3))] {
        let px = border_only_pixels(20, 20, RectF::new(4.0, 4.0, w, h), 6.0);
        assert!(alpha_at(&px, 20, target.0, target.1) > 0, "thin {w}x{h}");
        assert!(alpha_at(&px, 20, side.0, side.1) > 0, "thin side {w}x{h}");
    }
}
