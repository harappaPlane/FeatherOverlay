use crate::common;
use common::frame_support::{changed_in, changed_outside, pixel, rect_has_visible};
use common::palette_with;
use common::premul_ok;
use domain::{
    Language, ThemePalette, WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT,
    WRIST_MEDIA_TEX_WIDTH, WristMediaHit,
};
use ui_renderer::{DirtyRect, FontCache, WristMediaRenderSnapshot, WristMediaRenderer};
const W: u32 = 512;
const H: u32 = 116;
const ART_RECT: (u32, u32, u32, u32) = (16, 14, 60, 60);
const ARTWORK_BYTES: usize = 60 * 60 * 4;
fn snapshot(language: Language) -> WristMediaRenderSnapshot<'static> {
    WristMediaRenderSnapshot {
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 30,
        duration_secs: 120,
        generation: 1,
        title: "Song Title",
        artist: "Artist Name",
        artwork_rgba_pm: None,
        hovered: None,
        pressed: None,
        language,
    }
}
fn render(
    renderer: &mut WristMediaRenderer,
    snap: &WristMediaRenderSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> (Vec<u8>, DirtyRect) {
    let out = renderer.render(snap, palette, fonts);
    assert_eq!(
        (out.width, out.height),
        (WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT)
    );
    assert_eq!(out.pixels_rgba_pm.len(), (W * H * 4) as usize);
    (out.pixels_rgba_pm.to_vec(), out.dirty)
}
fn artwork_pm() -> Vec<u8> {
    let mut bytes = vec![0u8; ARTWORK_BYTES];
    for px in bytes.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[200, 60, 20, 255]);
    }
    bytes
}
#[test]
fn dimensions_and_idle_session_draw_glass_pill_with_music_fallback() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    assert_eq!(renderer.dimensions(), (512, 116));
    let mut fonts = FontCache::new();
    let mut snap = snapshot(Language::Ja);
    snap.has_session = false;
    snap.is_playing = false;
    snap.duration_secs = 0;
    snap.position_secs = 0;
    let (ja, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(W, H));
    assert!(premul_ok(&ja));
    assert_eq!(pixel(&ja, W, 0, 0), [0, 0, 0, 0], "glass pill corner");
    assert!(pixel(&ja, W, 256, 8)[3] > 0, "glass pill frame not visible");
    assert!(rect_has_visible(&ja, W, ART_RECT), "Music fallback missing");
    assert!(
        rect_has_visible(&ja, W, (88, 20, 222, 56)),
        "idle text missing"
    );
    snap.language = Language::En;
    let (en, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(W, H));
    assert!(premul_ok(&en));
    assert!(
        changed_in(&ja, &en, W, (88, 20, 222, 56)) > 0,
        "not_playing/waiting_for_media strings must differ by language"
    );
}
#[test]
fn valid_60x60_premultiplied_artwork_renders_into_artwork_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let snap = snapshot(Language::En);
    let (fallback, _) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert!(rect_has_visible(&fallback, W, ART_RECT));
    let artwork = artwork_pm();
    let mut with_art = snap;
    with_art.artwork_rgba_pm = Some(&artwork);
    let (rendered, dirty) = render(&mut renderer, &with_art, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(W, H));
    assert!(premul_ok(&rendered));
    assert!(changed_in(&fallback, &rendered, W, ART_RECT) > 0);
    assert_eq!(changed_outside(&fallback, &rendered, W, H, ART_RECT), 0);
    assert_eq!(
        pixel(&rendered, W, 46, 44),
        [200, 60, 20, 255],
        "artwork center must blit inside (16,14,60,60)"
    );
}
#[test]
fn position_only_change_targets_seek_dirty_rect_not_full_height() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(Language::Ja);
    let (base, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(W, H));
    snap.position_secs = 90;
    let (next, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    let expected = DirtyRect::from_tuple(WRIST_MEDIA_SEEK_DIRTY_RECT);
    assert_eq!(dirty, expected);
    assert!(dirty.height <= 30);
    let rect = (dirty.x, dirty.y, dirty.width, dirty.height);
    assert!(
        changed_in(&base, &next, W, rect) > 0,
        "seek bar did not change"
    );
    assert_eq!(changed_outside(&base, &next, W, H, rect), 0);
}
#[test]
fn generation_playback_hover_kind_and_language_changes_trigger_full_redraw() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let full = DirtyRect::full(W, H);
    let mut snap = snapshot(Language::En);
    let (_, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, full);
    snap.generation += 1;
    assert_eq!(
        render(&mut renderer, &snap, &palette, &mut fonts).1,
        full,
        "generation"
    );
    snap.is_playing = false;
    assert_eq!(
        render(&mut renderer, &snap, &palette, &mut fonts).1,
        full,
        "is_playing"
    );
    snap.hovered = Some(WristMediaHit::Prev);
    assert_eq!(
        render(&mut renderer, &snap, &palette, &mut fonts).1,
        full,
        "hovered kind None->Prev"
    );
    snap.hovered = Some(WristMediaHit::SeekBar(0.5));
    assert_eq!(
        render(&mut renderer, &snap, &palette, &mut fonts).1,
        full,
        "hovered kind Prev->SeekBar"
    );
    snap.language = Language::Ja;
    assert_eq!(
        render(&mut renderer, &snap, &palette, &mut fonts).1,
        full,
        "language"
    );
}
#[test]
fn unseekable_live_stream_renders_and_handles_seek_hover_cleanly() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let full = DirtyRect::full(W, H);
    let mut snap = snapshot(Language::En);
    snap.can_seek = false;
    snap.duration_secs = 0;
    snap.position_secs = 0;
    snap.title = "Live Stream";
    let (base, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, full);
    assert!(premul_ok(&base));
    assert!(
        rect_has_visible(&base, W, (22, 96, 468, 4)),
        "seek track missing"
    );
    snap.hovered = Some(WristMediaHit::SeekBar(f32::NAN));
    let (hovered, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, full);
    assert!(premul_ok(&hovered));
    snap.pressed = Some(WristMediaHit::SeekBar(0.25));
    let (pressed, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, full);
    assert!(premul_ok(&pressed));
    snap.hovered = None;
    snap.pressed = None;
    let (restored, dirty) = render(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, full);
    assert_eq!(restored, base);
}
