use std::path::PathBuf;

use crate::common::frame_support::{changed_in, changed_outside, pixel};
use crate::common::palette_with;
use domain::{
    Language, Rgba8, WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT, WRIST_MEDIA_TEX_WIDTH,
    WristMediaHit,
};
use ui_renderer::FontRole::UiRegular;
use ui_renderer::{
    DirtyRect, FontCache, GlassSurface, IconId, PathCmd, WristMediaRenderSnapshot,
    WristMediaRenderer, icon_commands,
};

#[test]
fn settings_icon_renders_closed_gear_with_clear_center_hole() {
    let cmds = icon_commands(IconId::Settings);
    let close_count = cmds.iter().filter(|c| matches!(c, PathCmd::Close)).count();
    assert_eq!(
        close_count, 2,
        "expected closed center hole and closed gear contour"
    );

    let mut s = GlassSurface::new(48, 48).unwrap();
    s.clear_base();
    s.reset_work_from_base();
    let white = Rgba8::new(255, 255, 255, 255);
    s.draw_icon(IconId::Settings, 12.0, 12.0, 24.0, 2.0, white);
    let out = s.output(DirtyRect::full(48, 48));
    let px = out.pixels_rgba_pm;

    assert_eq!(pixel(px, 48, 24, 24)[3], 0, "gear center must remain open");
    assert!(
        pixel(px, 48, 24, 14)[3] > 0 || pixel(px, 48, 24, 15)[3] > 0,
        "top gear tooth must be drawn"
    );
    assert!(
        pixel(px, 48, 24, 33)[3] > 0 || pixel(px, 48, 24, 34)[3] > 0,
        "bottom gear tooth must be drawn"
    );
}

#[test]
fn font_cache_handles_missing_fallback_and_renders_korean_when_present() {
    let mut missing =
        FontCache::with_fallback_paths(vec![PathBuf::from(r"Z:\nonexistent\font.ttf")]);
    assert!(missing.has_glyph_with_fallback(UiRegular, 'A'));
    assert!(!missing.has_glyph_with_fallback(UiRegular, '한'));

    let malgun = PathBuf::from(r"C:\Windows\Fonts\malgun.ttf");
    if !malgun.exists() {
        return;
    }
    let mut fonts = FontCache::new();
    assert!(fonts.has_glyph_with_fallback(UiRegular, '한'));
    let width = fonts.measure_text(UiRegular, 20.0, "안녕하세요");
    assert!(width > 40.0, "expected Korean advance > 40px, got {width}");

    let mut s = GlassSurface::new(200, 48).unwrap();
    s.clear_base();
    s.reset_work_from_base();
    let drawn_w = s.draw_text(
        &mut fonts,
        UiRegular,
        20.0,
        "안녕하세요",
        8.0,
        32.0,
        Rgba8::new(255, 255, 255, 255),
        None,
    );
    assert!(drawn_w > 40.0);
    let out = s.output(DirtyRect::full(200, 48));
    let any_ink = out
        .pixels_rgba_pm
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] > 0);
    assert!(any_ink, "expected non-empty rendered Korean pixels");
}

#[test]
fn media_seek_drag_updates_seek_rect_without_position_change() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = WristMediaRenderSnapshot {
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 30,
        duration_secs: 120,
        generation: 1,
        title: "Track",
        artist: "Artist",
        artwork_rgba_pm: None,
        hovered: Some(WristMediaHit::SeekBar(0.2)),
        pressed: Some(WristMediaHit::SeekBar(0.2)),
        language: Language::Ja,
    };

    let (start_px, dirty) = {
        let out = renderer.render(&snap, &palette, &mut fonts);
        (out.pixels_rgba_pm.to_vec(), out.dirty)
    };
    assert_eq!(
        dirty,
        DirtyRect::full(WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT)
    );

    snap.hovered = Some(WristMediaHit::SeekBar(0.8));
    snap.pressed = Some(WristMediaHit::SeekBar(0.8));
    let (drag_px, dirty) = {
        let out = renderer.render(&snap, &palette, &mut fonts);
        (out.pixels_rgba_pm.to_vec(), out.dirty)
    };
    let expected = DirtyRect::from_tuple(WRIST_MEDIA_SEEK_DIRTY_RECT);
    assert_eq!(dirty, expected);
    let rect = (dirty.x, dirty.y, dirty.width, dirty.height);
    assert!(changed_in(&start_px, &drag_px, WRIST_MEDIA_TEX_WIDTH, rect) > 0);
    assert_eq!(
        changed_outside(
            &start_px,
            &drag_px,
            WRIST_MEDIA_TEX_WIDTH,
            WRIST_MEDIA_TEX_HEIGHT,
            rect
        ),
        0
    );
}
