mod common;

use common::palette_with;
use common::wrist_support::{
    WIDTH, changed_in, changed_outside, clock, pixel, rect_is_transparent, render_frame, snapshot,
};
use domain::{
    DOCK_BUTTONS, DeviceBattery, DeviceRole, ThemeName, WRIST_CLOCK_DIRTY_RECT,
    WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_TOAST_RECT, WristButtonAction, WristToast, WristView,
    battery_detail_row_rect, button_px_rect,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

fn rect(t: (u32, u32, u32, u32)) -> DirtyRect {
    DirtyRect::from_tuple(t)
}

#[test]
fn first_full_then_empty_then_clock_only_partial_update() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));

    let (first, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 620));
    assert_eq!(renderer.render_count(), 1);

    let (same, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(dirty.is_empty());
    assert_eq!(same, first);
    assert_eq!(renderer.render_count(), 1);

    snap.clock = clock(12, 35);
    let (next, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, rect(WRIST_CLOCK_DIRTY_RECT));
    assert!(changed_in(&same, &next, WRIST_CLOCK_DIRTY_RECT) > 0);
    assert_eq!(changed_outside(&same, &next, WRIST_CLOCK_DIRTY_RECT), 0);
    assert_eq!(renderer.render_count(), 2);
}

#[test]
fn home_hmd_battery_change_updates_only_battery_dirty_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.batteries[0] = DeviceBattery {
        present: true,
        level: 0.61,
        is_charging: false,
    };
    let (next, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::new(404, 300, 96, 64));
    assert_eq!(dirty, rect(WRIST_HOME_BATTERY_DIRTY_RECT));
    assert!(changed_in(&base, &next, WRIST_HOME_BATTERY_DIRTY_RECT) > 0);
    assert_eq!(
        changed_outside(&base, &next, WRIST_HOME_BATTERY_DIRTY_RECT),
        0
    );

    // Non-HMD batteries are shown in BatteryDetail, not Home.
    snap.batteries[1] = DeviceBattery {
        present: true,
        level: 0.41,
        is_charging: true,
    };
    let (_, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(dirty.is_empty());
}

#[test]
fn dock_button_hover_round_trip_20_times_restores_exact_bits() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    let def = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleDesktop)
        .expect("dock button");
    let target = button_px_rect(def);
    assert_eq!((target.2, target.3), (80, 80));

    for cycle in 0..20 {
        snap.hovered = Some(WristButtonAction::ToggleDesktop);
        let (hovered, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, rect(target), "cycle {cycle} hover dirty");
        assert!(changed_in(&base, &hovered, target) > 0);
        assert_eq!(changed_outside(&base, &hovered, target), 0);

        snap.hovered = None;
        let (restored, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, rect(target), "cycle {cycle} restore dirty");
        assert_eq!(restored, base, "cycle {cycle} alpha accumulation drift");
    }
    assert_eq!(renderer.render_count(), 41);
}

#[test]
fn toast_appear_and_remove_update_only_toast_rect_and_restore_transparency() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.active_toast = Some(WristToast::low_battery(DeviceRole::Hmd, 20));
    let (shown, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, rect(WRIST_TOAST_RECT));
    assert!(changed_in(&base, &shown, WRIST_TOAST_RECT) > 0);
    assert_eq!(changed_outside(&base, &shown, WRIST_TOAST_RECT), 0);

    snap.active_toast = None;
    let (cleared, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, rect(WRIST_TOAST_RECT));
    assert!(rect_is_transparent(&cleared, 0, 0, WIDTH, 68));
    assert_eq!(pixel(&cleared, 0, 0), [0, 0, 0, 0]);
    assert_eq!(cleared, base);
}

#[test]
fn battery_detail_single_slot_change_updates_only_its_row_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::BatteryDetail, clock(12, 34));
    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.batteries[3] = DeviceBattery {
        present: true,
        level: 0.55,
        is_charging: false,
    };
    let (next, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    let row = battery_detail_row_rect(3).expect("row rect");
    assert_eq!(dirty, rect(row));
    assert!(changed_in(&base, &next, row) > 0);
    assert_eq!(changed_outside(&base, &next, row), 0);
}

#[test]
fn view_switch_theme_change_and_invalidate_request_full_redraws() {
    let charcoal = palette_with("charcoal", false, 1.0);
    let paper = palette_with("paper", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::Home, clock(12, 34));
    let _ = render_frame(&mut renderer, &snap, &charcoal, &mut fonts);
    let (_, dirty) = render_frame(&mut renderer, &snap, &charcoal, &mut fonts);
    assert!(dirty.is_empty());

    renderer.invalidate();
    let (_, dirty) = render_frame(&mut renderer, &snap, &charcoal, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 620));

    snap.view = WristView::QuickSettings;
    let (_, dirty) = render_frame(&mut renderer, &snap, &charcoal, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 620));

    snap.theme_name = ThemeName::from("paper").expect("theme");
    let (_, dirty) = render_frame(&mut renderer, &snap, &paper, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 620));
    assert_eq!(renderer.render_count(), 4);
}
