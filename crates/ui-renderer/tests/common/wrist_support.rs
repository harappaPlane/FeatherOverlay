#![allow(dead_code)]

use domain::{
    DeviceBattery, Hand, KeyboardLayoutKind, KeyboardSize, Language, MAX_TRACKED_DEVICES,
    ThemeName, ThemePalette, WallClockKey, WristView,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderSnapshot, WristRenderer};

pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 544;

pub fn clock(hour: u8, minute: u8) -> WallClockKey {
    WallClockKey::new(12, 21, 1, hour, minute)
}

pub fn snapshot(view: WristView, clock: WallClockKey) -> WristRenderSnapshot {
    WristRenderSnapshot {
        clock,
        view,
        hovered: None,
        pressed: None,
        media_player_visible: false,
        battery_detail_open: false,
        batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
        desktop_visible: true,
        keyboard_visible: false,
        can_add_window: true,
        block_vr_input: false,
        theme_name: ThemeName::from("charcoal").expect("theme name"),
        reduce_transparency: false,
        diagonal_meters: 1.38,
        keyboard_layout: KeyboardLayoutKind::Jis,
        keyboard_size: KeyboardSize::Compact,
        wrist_hand: Hand::Left,
        language: Language::Ja,
    }
}

pub fn render_frame(
    renderer: &mut WristRenderer,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> (Vec<u8>, DirtyRect) {
    let out = renderer.render(snap, palette, fonts);
    (out.pixels_rgba_pm.to_vec(), out.dirty)
}

pub fn render_with_new(
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
) -> (Vec<u8>, DirtyRect, u64) {
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let (frame, dirty) = render_frame(&mut renderer, snap, palette, &mut fonts);
    (frame, dirty, renderer.render_count())
}

pub fn pixel(frame: &[u8], x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * WIDTH + x) * 4) as usize;
    [frame[idx], frame[idx + 1], frame[idx + 2], frame[idx + 3]]
}

pub fn rect_is_transparent(frame: &[u8], x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel(frame, x, y) != [0, 0, 0, 0] {
                return false;
            }
        }
    }
    true
}

pub fn rect_has_visible(frame: &[u8], x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel(frame, x, y)[3] > 0 {
                return true;
            }
        }
    }
    false
}

pub fn changed_in(a: &[u8], b: &[u8], rect: (u32, u32, u32, u32)) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            if pixel(a, x, y) != pixel(b, x, y) {
                changed += 1;
            }
        }
    }
    changed
}

pub fn changed_outside(a: &[u8], b: &[u8], rect: (u32, u32, u32, u32)) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let inside = x >= rx && x < rx + rw && y >= ry && y < ry + rh;
            if !inside && pixel(a, x, y) != pixel(b, x, y) {
                changed += 1;
            }
        }
    }
    changed
}

pub fn changed_total(a: &[u8], b: &[u8]) -> usize {
    assert_eq!(a.len(), b.len());
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(x, y)| x != y)
        .count()
}
