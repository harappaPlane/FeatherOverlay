use crate::common;

use common::wrist_support::{
    HEIGHT, WIDTH, changed_in, changed_outside, changed_total, clock, pixel, rect_has_visible,
    rect_is_transparent, render_frame, snapshot,
};
use common::{palette_with, premul_ok};
use domain::{
    DOCK_BUTTONS, DeviceBattery, Hand, KeyboardLayoutKind, KeyboardSize, ThemeName,
    WRIST_GAP_Y_RANGE, WristButtonAction, WristView, button_px_rect,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderSnapshot, WristRenderer};

fn drawn(frame: &[u8]) -> bool {
    frame.as_chunks::<4>().0.iter().any(|px| px[3] > 0)
}

#[test]
fn fixed_resolution_and_four_themes_with_reduce_transparency_smoke() {
    let mut renderer = WristRenderer::new();
    assert_eq!(renderer.dimensions(), (512, 544));
    let mut fonts = FontCache::new();
    for theme in ["charcoal", "paper", "stone", "midnight"] {
        for reduce in [false, true] {
            let palette = palette_with(theme, reduce, 1.0);
            let mut snap = snapshot(WristView::Home, clock(12, 34));
            snap.theme_name = ThemeName::from(theme).expect("theme name");
            snap.reduce_transparency = reduce;
            let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
            assert_eq!(frame.len(), (WIDTH * HEIGHT * 4) as usize);
            assert_eq!(
                (dirty.x, dirty.y, dirty.width, dirty.height),
                (0, 0, 512, 544)
            );
            assert!(
                drawn(&frame) && premul_ok(&frame),
                "{theme} reduce={reduce}"
            );
        }
    }
}

#[test]
fn transparent_gap_between_plates_and_bottom_strip_are_fully_transparent() {
    let palette = palette_with("charcoal", false, 1.0);
    let snap = snapshot(WristView::Home, clock(12, 34));
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let (frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    let (gap_start, gap_end) = WRIST_GAP_Y_RANGE;
    assert_eq!((gap_start, gap_end), (300, 320));
    // Outer gap boundary rows are the 1px AA plate borders; interior is clear.
    assert!(rect_is_transparent(
        &frame,
        0,
        gap_start + 2,
        WIDTH,
        gap_end - 2
    ));
    assert!(rect_is_transparent(&frame, 0, 424, WIDTH, HEIGHT));
    assert!(rect_has_visible(&frame, 0, 0, WIDTH, 300));
    assert!(rect_has_visible(&frame, 0, 320, WIDTH, 424));
}

#[test]
fn home_and_quick_settings_render_distinct_frames() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut frames = Vec::new();
    for view in [WristView::Home, WristView::QuickSettings] {
        let snap = snapshot(view, clock(12, 34));
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, DirtyRect::full(512, 544));
        frames.push(frame);
    }
    assert_ne!(frames[0], frames[1]);
}

#[test]
fn home_updates_pixels_for_clock_battery_hover_press_and_toggles() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    let mut prev = render_frame(&mut renderer, &snap, &palette, &mut fonts).0;

    let mut check = |snap: &WristRenderSnapshot, prev: &mut Vec<u8>| {
        let (frame, _) = render_frame(&mut renderer, snap, &palette, &mut fonts);
        assert!(changed_total(prev, &frame) > 0);
        *prev = frame;
    };
    snap.clock = clock(12, 35);
    check(&snap, &mut prev);
    snap.batteries[0] = DeviceBattery {
        present: true,
        level: 0.80,
        is_charging: false,
    };
    check(&snap, &mut prev);
    snap.hovered = Some(WristButtonAction::ToggleDesktop);
    check(&snap, &mut prev);
    snap.pressed = Some(WristButtonAction::ToggleDesktop);
    check(&snap, &mut prev);
    snap.desktop_visible = false;
    check(&snap, &mut prev);
    snap.keyboard_visible = true;
    check(&snap, &mut prev);
    snap.media_player_visible = true;
    check(&snap, &mut prev);
}

#[test]
fn six_button_dock_toggles_media_accent_and_partial_dirty() {
    assert_eq!(DOCK_BUTTONS.len(), 6);
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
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

    snap.media_player_visible = false;
    let (restored, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, rect);
    assert_eq!(restored, base);
}

#[test]
fn quick_settings_field_changes_update_pixels() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::QuickSettings, clock(12, 34));
    let mut prev = render_frame(&mut renderer, &snap, &palette, &mut fonts).0;
    let mut check = |snap: &WristRenderSnapshot, prev: &mut Vec<u8>| {
        let (frame, _) = render_frame(&mut renderer, snap, &palette, &mut fonts);
        assert!(changed_total(prev, &frame) > 0);
        *prev = frame;
    };
    snap.theme_name = ThemeName::from("paper").expect("theme");
    check(&snap, &mut prev);
    snap.reduce_transparency = true;
    check(&snap, &mut prev);
    snap.diagonal_meters = 1.58;
    check(&snap, &mut prev);
    snap.keyboard_layout = KeyboardLayoutKind::Us;
    check(&snap, &mut prev);
    snap.keyboard_size = KeyboardSize::FullSize;
    check(&snap, &mut prev);
    snap.wrist_hand = Hand::Right;
    check(&snap, &mut prev);
}

#[test]
fn quick_settings_expanded_plate_bottom_strip_is_transparent() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let snap = snapshot(WristView::QuickSettings, clock(12, 34));
    let (frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(rect_is_transparent(&frame, 0, 528, WIDTH, HEIGHT));
    assert_eq!(pixel(&frame, 0, 0), [0, 0, 0, 0]);
}
