use crate::common;

use common::palette_with;
use domain::{
    DeviceBattery, Language, MAX_TRACKED_DEVICES, ThemePalette, WRIST_BATTERY_TEX_HEIGHT,
    WRIST_BATTERY_TEX_WIDTH, WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT,
    WRIST_MEDIA_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
    WRIST_TOAST_VISIBLE_SLOTS,
};
use ui_renderer::{
    DirtyRect, FontCache, WristBatteryRenderSnapshot, WristBatteryRenderer,
    WristMediaRenderSnapshot, WristMediaRenderer, WristToastRenderSnapshot, WristToastRenderer,
};

type Snap<'a> = WristMediaRenderSnapshot<'a>;

const MEDIA_FULL: DirtyRect = DirtyRect::full(WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT);
const BATTERY_FULL: DirtyRect = DirtyRect::full(WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT);
const TOAST_FULL: DirtyRect = DirtyRect::full(WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT);

fn media_snap<'a>(title: &'a str, artist: &'a str, artwork: Option<&'a [u8]>) -> Snap<'a> {
    WristMediaRenderSnapshot {
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 30,
        duration_secs: 120,
        generation: 7,
        title,
        artist,
        artwork_rgba_pm: artwork,
        hovered: None,
        pressed: None,
        language: Language::En,
    }
}

fn full(r: &mut WristMediaRenderer, s: &Snap<'_>, p: &ThemePalette, f: &mut FontCache, n: u64) {
    let dirty = r.render(s, p, f).dirty;
    assert_eq!(dirty, MEDIA_FULL);
    assert_eq!(r.render_count(), n);
}

macro_rules! cache_lifecycle {
    ($renderer:expr, $snap:expr, $fonts:expr, $charcoal:expr, $paper:expr, $full:expr) => {{
        let r = &mut $renderer;
        let f = &mut $fonts;
        assert_eq!(r.render_count(), 0);
        let dirty = r.render(&$snap, $charcoal, f).dirty;
        assert_eq!(dirty, $full);
        assert_eq!(r.render_count(), 1);
        let cached = r.render(&$snap, $charcoal, f).dirty;
        assert_eq!(cached, DirtyRect::default());
        assert_eq!(r.render_count(), 1);
        let themed = r.render(&$snap, $paper, f).dirty;
        assert_eq!(themed, $full);
        assert_eq!(r.render_count(), 2);
        r.invalidate();
        let invalidated = r.render(&$snap, $paper, f).dirty;
        assert_eq!(invalidated, $full);
        assert_eq!(r.render_count(), 3);
    }};
}

#[test]
fn media_renderer_caches_identical_frame_seeks_and_invalidates() {
    let charcoal = palette_with("charcoal", false, 1.0);
    let paper = palette_with("paper", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = media_snap("Song A", "Art A", None);

    assert_eq!(renderer.render_count(), 0);
    full(&mut renderer, &snap, &charcoal, &mut fonts, 1);

    let cached = renderer.render(&snap, &charcoal, &mut fonts).dirty;
    assert_eq!(cached, DirtyRect::default());
    assert_eq!(renderer.render_count(), 1);

    snap.position_secs += 1;
    let seek = renderer.render(&snap, &charcoal, &mut fonts).dirty;
    assert_eq!(seek, DirtyRect::from_tuple(WRIST_MEDIA_SEEK_DIRTY_RECT));
    assert_eq!(renderer.render_count(), 2);

    let cached_after_seek = renderer.render(&snap, &charcoal, &mut fonts).dirty;
    assert_eq!(cached_after_seek, DirtyRect::default());
    assert_eq!(renderer.render_count(), 2);

    renderer.invalidate();
    full(&mut renderer, &snap, &charcoal, &mut fonts, 3);
    full(&mut renderer, &snap, &paper, &mut fonts, 4);
}

#[test]
fn media_renderer_visual_key_tracks_hash_order_text_artwork_and_palette() {
    let charcoal = palette_with("charcoal", false, 1.0);
    let paper = palette_with("paper", false, 1.0);
    let mut renderer = WristMediaRenderer::new();
    let mut fonts = FontCache::new();
    let mut art_a = vec![0u8; 60 * 60 * 4];
    for px in art_a.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[10, 20, 30, 255]);
    }
    let mut art_b = art_a.clone();
    art_b[0] = 11;
    let short16 = [0u8; 16];
    let short32 = [0u8; 32];
    let mut snap = media_snap("ab", "Art A", None);

    full(&mut renderer, &snap, &charcoal, &mut fonts, 1);
    snap.title = "ba";
    full(&mut renderer, &snap, &charcoal, &mut fonts, 2);
    snap.title = "Song B";
    full(&mut renderer, &snap, &charcoal, &mut fonts, 3);
    snap.artist = "Art B";
    full(&mut renderer, &snap, &charcoal, &mut fonts, 4);
    snap.artwork_rgba_pm = Some(&art_a);
    full(&mut renderer, &snap, &charcoal, &mut fonts, 5);
    snap.artwork_rgba_pm = Some(&art_b);
    full(&mut renderer, &snap, &charcoal, &mut fonts, 6);
    snap.artwork_rgba_pm = Some(&short16);
    full(&mut renderer, &snap, &charcoal, &mut fonts, 7);
    snap.artwork_rgba_pm = Some(&short32);
    full(&mut renderer, &snap, &charcoal, &mut fonts, 8);

    assert_eq!(snap.generation, 7);
    let cached = renderer.render(&snap, &charcoal, &mut fonts).dirty;
    assert_eq!(cached, DirtyRect::default());
    assert_eq!(renderer.render_count(), 8);
    full(&mut renderer, &snap, &paper, &mut fonts, 9);
}

#[test]
fn battery_renderer_caches_identical_snapshot_palette_and_invalidate() {
    let charcoal = palette_with("charcoal", false, 1.0);
    let paper = palette_with("paper", false, 1.0);
    let mut renderer = WristBatteryRenderer::new();
    let mut fonts = FontCache::new();
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    batteries[0].present = true;
    batteries[0].level = 0.5;
    batteries[0].is_charging = true;
    let snap = WristBatteryRenderSnapshot {
        batteries,
        scroll_row: 0,
        language: Language::En,
    };
    cache_lifecycle!(renderer, snap, fonts, &charcoal, &paper, BATTERY_FULL);
}

#[test]
fn toast_renderer_caches_identical_snapshot_palette_and_invalidate() {
    let charcoal = palette_with("charcoal", false, 1.0);
    let paper = palette_with("paper", false, 1.0);
    let mut renderer = WristToastRenderer::new();
    let mut fonts = FontCache::new();
    let snap = WristToastRenderSnapshot {
        entries: [None; WRIST_TOAST_VISIBLE_SLOTS],
        windows_cards: [None; WRIST_TOAST_VISIBLE_SLOTS],
        now_ms: 0,
        total_count: 0,
        scroll_row: 0,
        hovered: None,
        pressed: None,
        language: Language::En,
    };
    cache_lifecycle!(renderer, snap, fonts, &charcoal, &paper, TOAST_FULL);
}
