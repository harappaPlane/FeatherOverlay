use crate::common;

use common::wrist_support::{
    HEIGHT, WIDTH, changed_in, changed_outside, changed_total, clock, pixel, rect_has_visible,
    rect_is_transparent, render_frame, snapshot,
};
use common::{drawn, palette_with, premul_ok};
use domain::{
    DOCK_BUTTONS, DeviceBattery, WRIST_GAP_Y_RANGE, WRIST_HOME_BATTERY_HIT_RECT, WristButtonAction,
    button_px_rect,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

fn has_accent_pixel(frame: &[u8], rect: (u32, u32, u32, u32), accent: [u8; 4]) -> bool {
    let (rx, ry, rw, rh) = rect;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            let px = pixel(frame, x, y);
            if px == [accent[0], accent[1], accent[2], 255] {
                return true;
            }
        }
    }
    false
}

#[test]
fn fixed_resolution_and_four_themes_with_reduce_transparency_smoke() {
    let mut renderer = WristRenderer::new();
    assert_eq!(renderer.dimensions(), (512, 424));
    let mut fonts = FontCache::new();
    for theme in ["charcoal", "paper", "stone", "midnight"] {
        for reduce in [false, true] {
            let palette = palette_with(theme, reduce, 1.0);
            let snap = snapshot(clock(12, 34));
            let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
            assert_eq!(frame.len(), (WIDTH * HEIGHT * 4) as usize);
            assert_eq!(
                (dirty.x, dirty.y, dirty.width, dirty.height),
                (0, 0, 512, 424)
            );
            assert!(
                drawn(&frame) && premul_ok(&frame),
                "{theme} reduce={reduce}"
            );
        }
    }
}

#[test]
fn transparent_gap_between_plates_and_lower_rows() {
    let palette = palette_with("charcoal", false, 1.0);
    let snap = snapshot(clock(12, 34));
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let (frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    let (gap_start, gap_end) = WRIST_GAP_Y_RANGE;
    assert_eq!((gap_start, gap_end), (300, 320));
    assert!(rect_is_transparent(&frame, 0, gap_start, WIDTH, gap_end));
    assert!(rect_has_visible(&frame, 0, 0, WIDTH, 300));
    assert!(rect_has_visible(&frame, 0, 320, WIDTH, HEIGHT));
    assert_eq!(pixel(&frame, 0, 423), [0, 0, 0, 0]);
}

#[test]
fn settings_visible_lights_only_gear_icon_and_dot_in_accent() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let def = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleSettings)
        .expect("ToggleSettings dock button");
    let target = button_px_rect(def);
    assert_eq!(target, (425, 332, 72, 80));
    let mut snap = snapshot(clock(12, 34));
    snap.settings_visible = false;
    let (off, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(!has_accent_pixel(&off, target, palette.accent.0));

    snap.settings_visible = true;
    let (lit, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::from_tuple(target));
    assert!(changed_in(&off, &lit, target) > 0);
    assert_eq!(changed_outside(&off, &lit, target), 0);
    assert!(has_accent_pixel(&lit, target, palette.accent.0));

    snap.settings_visible = false;
    let (restored, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::from_tuple(target));
    assert_eq!(restored, off);
}

#[test]
fn battery_idle_is_borderless_and_hovered_uses_capsule_pill() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(clock(12, 34));
    let (absent, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.batteries[0] = DeviceBattery {
        present: true,
        level: 0.80,
        is_charging: false,
    };
    let (idle, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(!dirty.is_empty());
    assert!(changed_in(&absent, &idle, WRIST_HOME_BATTERY_HIT_RECT) > 0);
    let (bx, by, bw, _) = WRIST_HOME_BATTERY_HIT_RECT;
    let probe = (bx + bw / 2, by + 4);
    assert_eq!(
        pixel(&absent, probe.0, probe.1),
        pixel(&idle, probe.0, probe.1),
        "idle battery must not draw a pill background"
    );

    snap.hovered = Some(WristButtonAction::ToggleBatteryDetail);
    let (hovered, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(!dirty.is_empty());
    assert_ne!(
        pixel(&idle, probe.0, probe.1),
        pixel(&hovered, probe.0, probe.1),
        "hovered battery must light up a capsule background"
    );
    assert_eq!(
        changed_outside(&idle, &hovered, WRIST_HOME_BATTERY_HIT_RECT),
        0
    );

    snap.hovered = None;
    let (restored, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(restored, idle);
}

#[test]
fn home_updates_pixels_for_desktop_and_keyboard_toggles() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(clock(12, 34));
    let mut prev = render_frame(&mut renderer, &snap, &palette, &mut fonts).0;
    for step in 0..3 {
        match step {
            0 => snap.desktop_visible = false,
            1 => snap.keyboard_visible = true,
            _ => snap.media_player_visible = true,
        }
        let (frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert!(changed_total(&prev, &frame) > 0);
        assert!(premul_ok(&frame));
        prev = frame;
    }
}

#[test]
fn six_button_dock_toggles_media_accent_and_partial_dirty() {
    assert_eq!(DOCK_BUTTONS.len(), 6);
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(clock(12, 34));
    let def = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleMediaPlayer)
        .expect("ToggleMediaPlayer dock button");
    let target = button_px_rect(def);
    assert_eq!(target, (343, 332, 72, 80));
    let rect = DirtyRect::from_tuple(target);
    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.media_player_visible = true;
    let (enabled, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, rect);
    assert!(changed_in(&base, &enabled, target) > 0);
    assert_eq!(changed_outside(&base, &enabled, target), 0);
    assert!(has_accent_pixel(&enabled, target, palette.accent.0));

    snap.media_player_visible = false;
    let (restored, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, rect);
    assert_eq!(restored, base);
}
