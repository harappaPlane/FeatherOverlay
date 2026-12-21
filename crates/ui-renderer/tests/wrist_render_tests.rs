mod common;

use common::wrist_support::{
    HEIGHT, WIDTH, changed_in, changed_outside, changed_total, clock, pixel, rect_has_visible,
    rect_is_transparent, render_frame, snapshot,
};
use common::{palette_with, premul_ok};
use domain::{
    DeviceBattery, DeviceRole, Hand, KeyboardLayoutKind, KeyboardSize, ThemeName,
    WRIST_GAP_Y_RANGE, WRIST_TOAST_RECT, WristToast, WristView, battery_detail_row_rect,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderSnapshot, WristRenderer};

fn drawn(frame: &[u8]) -> bool {
    frame.as_chunks::<4>().0.iter().any(|px| px[3] > 0)
}

#[test]
fn fixed_resolution_and_four_themes_with_reduce_transparency_smoke() {
    let mut renderer = WristRenderer::new();
    assert_eq!(renderer.dimensions(), (512, 620));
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
                (0, 0, 512, 620)
            );
            assert!(
                drawn(&frame) && premul_ok(&frame),
                "{theme} reduce={reduce}"
            );
        }
    }
}

#[test]
fn transparent_gap_and_upper_toast_band_are_fully_transparent() {
    let palette = palette_with("charcoal", false, 1.0);
    let snap = snapshot(WristView::Home, clock(12, 34));
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let (frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    let (gap_start, gap_end) = WRIST_GAP_Y_RANGE;
    assert_eq!((gap_start, gap_end), (376, 396));
    // Interior rows between the two plates are fully transparent (the 1px
    // anti-aliased plate borders touch the outer boundary rows).
    assert!(rect_is_transparent(
        &frame,
        0,
        gap_start + 2,
        WIDTH,
        gap_end - 2
    ));
    assert!(rect_is_transparent(&frame, 0, 0, WIDTH, 64));
    assert!(rect_has_visible(&frame, 0, 76, WIDTH, 376));
}

#[test]
fn home_battery_detail_and_quick_settings_render_distinct_frames() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut frames = Vec::new();
    for view in [
        WristView::Home,
        WristView::BatteryDetail,
        WristView::QuickSettings,
    ] {
        let snap = snapshot(view, clock(12, 34));
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, DirtyRect::full(512, 620));
        frames.push(frame);
    }
    assert_ne!(frames[0], frames[1]);
    assert_ne!(frames[0], frames[2]);
    assert_ne!(frames[1], frames[2]);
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
    snap.hovered = Some(domain::WristButtonAction::ToggleDesktop);
    check(&snap, &mut prev);
    snap.pressed = Some(domain::WristButtonAction::ToggleDesktop);
    check(&snap, &mut prev);
    snap.desktop_visible = false;
    check(&snap, &mut prev);
    snap.keyboard_visible = true;
    check(&snap, &mut prev);
}

#[test]
fn battery_detail_renders_all_eight_slots_in_their_rows() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::BatteryDetail, clock(12, 34));
    let mut prev = render_frame(&mut renderer, &snap, &palette, &mut fonts).0;
    for slot in 0..8 {
        snap.batteries[slot] = DeviceBattery {
            present: true,
            level: 0.9 - slot as f32 * 0.1,
            is_charging: slot % 2 == 1,
        };
        let (frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        let rect = battery_detail_row_rect(slot).expect("row rect");
        assert!(
            changed_in(&prev, &frame, rect) > 0,
            "slot {slot} row missing"
        );
        assert_eq!(
            changed_outside(&prev, &frame, rect),
            0,
            "slot {slot} touched other rows"
        );
        prev = frame;
    }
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
fn wrist_toast_draws_in_upper_band_and_clears_to_transparent() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    let base = render_frame(&mut renderer, &snap, &palette, &mut fonts).0;
    assert!(rect_is_transparent(&base, 0, 0, WIDTH, 64));
    let (rx, ry, rw, rh) = WRIST_TOAST_RECT;

    for toast in [
        WristToast::low_battery(DeviceRole::Hmd, 15),
        WristToast::notice("hello"),
    ] {
        snap.active_toast = Some(toast);
        let (shown, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert!(rect_has_visible(&shown, 0, 0, WIDTH, 64));
        assert!(changed_in(&base, &shown, (rx, ry, rw, rh)) > 0);
        assert_eq!(
            changed_outside(&base, &shown, (rx, ry, rw, rh)),
            0,
            "toast leaked outside toast rect"
        );
        snap.active_toast = None;
        let (cleared, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert!(rect_is_transparent(&cleared, 0, 0, WIDTH, 64));
        assert_eq!(pixel(&cleared, 0, 0), [0, 0, 0, 0]);
    }
}
