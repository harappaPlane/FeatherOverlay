mod common;

use common::{
    H, PANEL, W, charcoal, check_cmd, drawn, full_output, palette_with, panel_surface, premul_ok,
};
use domain::{Rgba8, ThemePalette};
use ui_renderer::FontRole::{ClockLight, UiMedium, UiRegular};
use ui_renderer::{ALL_ICONS, DirtyRect, FontCache, GlassSurface, IconId, RectF, icon_commands};

const CLOCK: &str = "12:34";
const DATE: &str = "12/21 (月) 85%";

#[test]
fn four_themes_and_reduce_transparency_render_valid_premultiplied_pixels() {
    for theme in ["charcoal", "paper", "stone", "midnight"] {
        let mut centers = [0u8; 2];
        for (slot, reduce) in [false, true].into_iter().enumerate() {
            let pal = palette_with(theme, reduce, 1.0);
            let mut s = panel_surface(&pal, PANEL);
            assert_eq!((s.width(), s.height()), (W, H));
            let mut f = FontCache::new();
            let tp = pal.text_primary;
            let (pr, sr) = (
                RectF::new(20.0, 20.0, 72.0, 24.0),
                RectF::new(110.0, 128.0, 100.0, 6.0),
            );
            s.draw_pill(pr, pal.accent, Some((pal.border, 1.0)));
            s.draw_circle(56.0, 92.0, 10.0, pal.accent);
            s.draw_slider(sr, 0.5, &pal);
            s.draw_icon(IconId::Settings, 188.0, 100.0, 24.0, 2.0, tp);
            let a = s.draw_text(&mut f, ClockLight, 22.0, CLOCK, 150.0, 78.0, tp, None);
            let b = s.draw_text(&mut f, UiRegular, 11.0, DATE, 20.0, 142.0, tp, None);
            let c = s.draw_text(&mut f, UiMedium, 12.0, "設定", 20.0, 60.0, tp, None);
            assert!(a > 0.0 && b > 0.0 && c > 0.0, "{theme} {reduce}: text");
            let out = s.output(DirtyRect::full(W, H));
            assert_eq!((out.width, out.height), (W, H));
            assert_eq!(out.dirty, DirtyRect::full(W, H));
            assert_eq!(out.pixels_rgba_pm.len(), (W * H * 4) as usize);
            assert!(drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm));
            centers[slot] = out.pixels_rgba_pm[((80 * W + 128) * 4 + 3) as usize];
            if reduce {
                assert!(centers[slot] >= 224, "{theme}: center alpha < 224");
            }
        }
        assert!(centers[1] >= centers[0], "{theme}: alpha lowered");
    }
}

#[test]
fn border_strength_zero_removes_border_and_changes_perimeter_pixels() {
    let bare = palette_with("charcoal", false, 0.0);
    assert_eq!(bare.border.a(), 0);
    let full = palette_with("charcoal", false, 1.0);
    assert!(full.border.a() > 0);

    let rect = RectF::new(16.0, 16.0, 224.0, 128.0);
    let render = |pal: &ThemePalette| -> Vec<u8> {
        let s = panel_surface(pal, rect);
        let out = s.output(DirtyRect::full(W, H));
        assert!(drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm));
        out.pixels_rgba_pm.to_vec()
    };
    let (a, b) = (render(&bare), render(&full));
    let mut diffs = 0usize;
    for y in 15..146u32 {
        for x in 15..242u32 {
            let band = (15..=17).contains(&x)
                || (238..=241).contains(&x)
                || (15..=17).contains(&y)
                || (142..=145).contains(&y);
            let i = ((y * W + x) * 4) as usize;
            if band && a[i..i + 4] != b[i..i + 4] {
                diffs += 1;
            }
        }
    }
    assert!(diffs > 0, "borderless must differ at perimeter");
}

#[test]
fn hover_round_trip_restores_base_bytes_without_alpha_accumulation() {
    let pal = charcoal();
    let mut s = panel_surface(&pal, PANEL);
    let initial = full_output(&s);
    assert!(drawn(&initial));
    let hover = RectF::new(30.0, 30.0, 80.0, 40.0);
    let restore = DirtyRect::new(30, 30, 80, 40).with_margin(2, W, H);
    for cycle in 0..20 {
        s.draw_rounded_rect(hover, 6.0, pal.surface_hover, None);
        assert_ne!(full_output(&s), initial, "cycle {cycle}: hover no-op");
        s.restore_rect_from_base(restore);
        assert_eq!(full_output(&s), initial, "cycle {cycle}: drift");
    }
    assert_eq!(s.base_pixels_rgba_pm(), initial.as_slice());
}

#[test]
fn font_cache_prewarms_measures_and_composites_premultiplied_text() {
    let mut f = FontCache::new();
    assert!(f.cached_glyph_count() > 0);
    assert!(f.measure_text(ClockLight, 24.0, CLOCK) > 0.0);
    assert!(f.measure_text(UiRegular, 16.0, "85%") > 0.0);
    assert!(f.measure_text(UiMedium, 16.0, "テーマ") > 0.0);
    for role in [ClockLight, UiRegular, UiMedium] {
        for px in [f32::NAN, -10.0, 0.0, f32::INFINITY] {
            let measured = f.measure_text(role, px, "85%");
            assert!(measured.abs() <= f32::EPSILON, "{role:?} {px}");
        }
    }
    let pal = charcoal();
    let tp = pal.text_primary;
    for shadow in [None, Some(pal.text_shadow)] {
        let mut s = panel_surface(&pal, PANEL);
        let before = full_output(&s);
        let adv = s.draw_text(&mut f, ClockLight, 32.0, CLOCK, 60.0, 90.0, tp, shadow);
        assert!(adv > 0.0);
        let out = s.output(DirtyRect::full(W, H));
        assert_ne!(out.pixels_rgba_pm, before.as_slice());
        assert!(premul_ok(out.pixels_rgba_pm), "shadow={shadow:?}");
    }
}

#[test]
fn all_icons_have_valid_24px_geometry_and_render_premultiplied() {
    assert_eq!(ALL_ICONS.len(), 11);
    for (i, icon) in ALL_ICONS.iter().enumerate() {
        assert!(!ALL_ICONS[..i].contains(icon), "duplicate {icon:?}");
    }
    let pal = charcoal();
    for &icon in ALL_ICONS {
        let cmds = icon_commands(icon);
        assert!(!cmds.is_empty(), "{icon:?}");
        for cmd in cmds.iter().copied() {
            check_cmd(cmd, icon);
        }
        let mut s = GlassSurface::new(64, 64).expect("surface");
        s.clear_base();
        s.draw_icon(icon, 8.0, 8.0, 24.0, 2.0, pal.text_primary);
        let out = s.output(DirtyRect::full(64, 64));
        assert!(drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm));
    }
    let color = Rgba8::new(255, 255, 255, 255);
    for size in [f32::NAN, 0.0, -1.0] {
        for stroke in [f32::NAN, 0.0, -1.0] {
            let mut s = GlassSurface::new(64, 64).expect("surface");
            s.clear_base();
            s.draw_icon(IconId::Plus, 8.0, 8.0, size, stroke, color);
            let out = s.output(DirtyRect::full(64, 64));
            assert_eq!(out.pixels_rgba_pm.len(), 64 * 64 * 4);
            assert!(premul_ok(out.pixels_rgba_pm));
        }
    }
}

#[test]
fn dirty_rect_margins_and_defensive_surface_bounds_are_safe() {
    assert!(GlassSurface::new(0, 100).is_none());
    assert!(GlassSurface::new(100, 0).is_none());
    let margin = |x, y, w, h, m, mw, mh| DirtyRect::new(x, y, w, h).with_margin(m, mw, mh);
    assert_eq!(
        margin(0, 0, 10, 10, 2, 100, 100),
        DirtyRect::new(0, 0, 12, 12)
    );
    assert_eq!(
        margin(0, 0, 10, 10, 10, 20, 20),
        DirtyRect::new(0, 0, 20, 20)
    );
    assert_eq!(
        margin(50, 50, 10, 10, 5, 60, 60),
        DirtyRect::new(45, 45, 15, 15)
    );
    assert_eq!(DirtyRect::full(W, H), DirtyRect::new(0, 0, W, H));
    assert!(!DirtyRect::full(W, H).is_empty());
    assert!(DirtyRect::new(0, 0, 0, 10).is_empty());
    assert!(DirtyRect::new(0, 0, 10, 0).is_empty());
    let clamped = DirtyRect::new(90, 90, 20, 20).clamp_to(100, 100);
    assert_eq!(clamped, DirtyRect::new(90, 90, 10, 10));
    assert!(
        DirtyRect::new(120, 120, 10, 10)
            .clamp_to(100, 100)
            .is_empty()
    );

    let pal = charcoal();
    for ratio in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0, 5.0] {
        let mut s = GlassSurface::new(128, 32).expect("surface");
        s.clear_base();
        s.draw_slider(RectF::new(8.0, 12.0, 112.0, 8.0), ratio, &pal);
        let out = s.output(DirtyRect::full(128, 32));
        assert!(
            drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm),
            "{ratio}"
        );
    }
}
