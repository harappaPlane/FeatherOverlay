mod common;

use common::wrist_support::{
    WIDTH, changed_in, changed_outside, clock, rect_is_transparent, render_frame, render_with_new,
    snapshot,
};
use common::{drawn, palette_with, premul_ok};
use domain::{
    DeviceBattery, DeviceRole, KeyboardLayoutKind, KeyboardSize, Language, Rgba8, ThemeName,
    ThemePalette, WRIST_CLOCK_DIRTY_RECT, WRIST_GAP_Y_RANGE, WRIST_HOME_BATTERY_DIRTY_RECT,
    WallClockKey, WristButtonAction, WristToast, WristView,
};
use ui_renderer::{
    DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache, KeyboardRenderer,
    WristRenderer,
};

const THEMES: [&str; 4] = ["charcoal", "paper", "stone", "midnight"];
#[rustfmt::skip]
fn bat(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery { present: true, level, is_charging }
}
fn bar_snapshot(opacity_percent: u8) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: false,
        settings_open: true,
        current_monitor_idx: 0,
        monitor_count: 3,
        fps: 30,
        opacity_percent,
        hovered: None,
        pressed: None,
        language: Language::Ja,
    }
}
fn contrast_ratio(fg: Rgba8, panel: Rgba8, bg: [u8; 3]) -> f64 {
    let a = f32::from(panel.a()) / 255.0;
    let c = |p: u8, b: u8| (f32::from(p) * a + f32::from(b) * (1.0 - a)).round() as u8;
    let (pr, pg, pb) = (panel.r(), panel.g(), panel.b());
    let comp = Rgba8([c(pr, bg[0]), c(pg, bg[1]), c(pb, bg[2]), 255]);
    let lf = f64::from(fg.relative_luminance());
    let lb = f64::from(comp.relative_luminance());
    (lf.max(lb) + 0.05) / (lf.min(lb) + 0.05)
}
fn dark_bright(palette: &ThemePalette) -> (f64, f64) {
    let (fg, bg) = (palette.text_primary, palette.panel_bg);
    let dark = contrast_ratio(fg, bg, [0, 0, 0]);
    (dark, contrast_ratio(fg, bg, [255, 255, 255]))
}
fn check_premul(label: &str, px: &[u8]) {
    assert!(drawn(px) && premul_ok(px), "{label} premul/drawn");
}

#[test]
fn font_cache_prewarms_wrist_clock_battery_and_slider_glyphs() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let initial = fonts.cached_glyph_count();
    assert!(initial > 0, "FontCache::new must prewarm glyphs");
    let mut renderer = WristRenderer::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    snap.batteries[0] = bat(0.85, false);
    let _ = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(fonts.cached_glyph_count(), initial);
    for step in 0..9 {
        match step {
            0 => snap.clock = clock(12, 35),
            1 => snap.clock = clock(23, 59),
            2 => snap.clock = clock(0, 0),
            3 => snap.batteries[0] = bat(0.72, true),
            4 => snap.batteries[0] = bat(0.18, false),
            5 => snap.active_toast = Some(WristToast::low_battery(DeviceRole::Hmd, 9)),
            6 => snap.active_toast = Some(WristToast::low_battery(DeviceRole::LeftController, 9)),
            7 => snap.active_toast = Some(WristToast::low_battery(DeviceRole::RightController, 9)),
            _ => snap.active_toast = Some(WristToast::low_battery(DeviceRole::Tracker(0), 9)),
        }
        let _ = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(fonts.cached_glyph_count(), initial, "step {step}");
    }
    assert_eq!(renderer.render_count(), 10);
    let mut bar = DesktopBarRenderer::new();
    let mut bar_snap = bar_snapshot(100);
    let out = bar.render(&bar_snap, &palette, &mut fonts);
    assert_eq!(out.dirty, DirtyRect::full(640, 480));
    let after_bar_init = fonts.cached_glyph_count();
    for pct in [55u8, 10] {
        bar_snap.opacity_percent = pct;
        let out = bar.render(&bar_snap, &palette, &mut fonts);
        assert!(!out.dirty.is_empty() && out.dirty != DirtyRect::full(640, 480));
        assert_eq!(fonts.cached_glyph_count(), after_bar_init, "slider {pct}");
    }
    assert_eq!(bar.render_count(), 3);
}

#[test]
fn wrist_minute_partial_updates_match_full_render_byte_for_byte_with_zero_garbage() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let states = [
        (12, 21, 0, 0, 0),
        (12, 22, 1, 9, 59),
        (12, 23, 2, 10, 0),
        (12, 24, 3, 12, 34),
        (12, 25, 4, 18, 47),
        (12, 26, 5, 23, 59),
        (12, 27, 6, 8, 8),
    ];
    let (m, d, w, h, min) = states[0];
    let mut snap = snapshot(WristView::Home, WallClockKey::new(m, d, w, h, min));
    let (mut prev, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 620));
    let clock_rect = WRIST_CLOCK_DIRTY_RECT;
    for &(m, d, w, h, min) in &states[1..] {
        snap.clock = WallClockKey::new(m, d, w, h, min);
        let (next, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, DirtyRect::from_tuple(clock_rect));
        let leaked = changed_outside(&prev, &next, clock_rect);
        assert_eq!(leaked, 0, "{m}/{d}");
        assert!(changed_in(&prev, &next, clock_rect) > 0, "{m}/{d}");
        let fresh = render_with_new(&snap, &palette).0;
        assert_eq!(next, fresh, "{m}/{d} {h:02}:{min:02} drift");
        prev = next;
    }
    assert_eq!(renderer.render_count(), 7);
}

#[test]
fn wrist_battery_hover_round_trip_has_zero_leak_outside_dirty_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    snap.batteries[0] = bat(0.85, false);
    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    let rect = WRIST_HOME_BATTERY_DIRTY_RECT;
    let expected = DirtyRect::from_tuple(rect);
    let action = WristButtonAction::ToggleBatteryDetail;
    for cycle in 0..20 {
        snap.hovered = Some(action);
        snap.pressed = None;
        let (hovered, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, expected, "cycle {cycle} hover");
        assert_eq!(changed_outside(&base, &hovered, rect), 0);
        snap.pressed = Some(action);
        let (pressed, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, expected, "cycle {cycle} press");
        assert_eq!(changed_outside(&hovered, &pressed, rect), 0);
        snap.hovered = None;
        snap.pressed = None;
        let (restored, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, expected, "cycle {cycle} restore");
        assert_eq!(changed_outside(&pressed, &restored, rect), 0);
        assert_eq!(restored, base, "cycle {cycle} leak");
    }
    assert_eq!(renderer.render_count(), 61);
}

#[test]
fn all_four_themes_premultiplied_no_dark_fringe_and_contrast_with_reduce_transparency() {
    let mut fonts = FontCache::new();
    for theme in THEMES {
        let normal = palette_with(theme, false, 1.0);
        let reduced = palette_with(theme, true, 1.0);
        assert!(reduced.panel_bg.a() >= 224, "{theme} panel alpha");
        assert_eq!(reduced.glass_sheen_top.a(), normal.glass_sheen_top.a() / 2);
        let (normal_dark, normal_bright) = dark_bright(&normal);
        let normal_worst = normal_dark.min(normal_bright);
        assert!(normal_worst >= 3.5, "{theme} {normal_worst}");
        let native = [normal_dark, normal_bright][usize::from(normal.panel_bg.is_light())];
        assert!(native >= 4.5, "{theme} native {native}");
        let (red_dark, red_bright) = dark_bright(&reduced);
        let red_worst = red_dark.min(red_bright);
        assert!(red_worst > normal_worst || red_worst >= 7.0, "{theme}");
        for reduce in [false, true] {
            let palette = palette_with(theme, reduce, 1.0);
            let mut snap = snapshot(WristView::Home, clock(12, 34));
            snap.theme_name = ThemeName::from(theme).expect("theme");
            snap.reduce_transparency = reduce;
            snap.active_toast = Some(WristToast::low_battery(DeviceRole::Hmd, 15));
            let mut wrist = WristRenderer::new();
            let (frame, dirty) = render_frame(&mut wrist, &snap, &palette, &mut fonts);
            assert_eq!(dirty, DirtyRect::full(512, 620));
            check_premul(&format!("{theme}/{reduce} wrist"), &frame);
            let (g0, g1) = WRIST_GAP_Y_RANGE;
            // Outer gap boundary rows are the 1px AA plate borders; interior must be clear.
            let gap_ok = rect_is_transparent(&frame, 0, g0 + 1, WIDTH, g1 - 1);
            assert!(gap_ok, "{theme}/{reduce} gap");
            let mut kb = KeyboardRenderer::new(KeyboardLayoutKind::Jis, KeyboardSize::Compact);
            let out = kb.render_full(&palette, &mut fonts);
            check_premul(&format!("{theme}/{reduce} kb"), out.pixels_rgba_pm);
            let mut bar = DesktopBarRenderer::new();
            let bar_snap = bar_snapshot(55);
            let out = bar.render(&bar_snap, &palette, &mut fonts);
            check_premul(&format!("{theme}/{reduce} bar"), out.pixels_rgba_pm);
        }
    }
}
