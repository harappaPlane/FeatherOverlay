use crate::common;

use common::wrist_support::{
    changed_in, changed_outside, clock, render_frame, render_with_new, snapshot,
};
use common::{palette_with, premul_ok};
use domain::{
    DeviceBattery, WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_HOME_BATTERY_HIT_RECT, WristButtonAction,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

fn bat(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

#[test]
fn charging_100_percent_fits_inside_home_battery_hit_rect_and_restores_on_hover() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(clock(12, 34));
    let (empty_base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.batteries[0] = bat(1.0, true);
    let (charging_100, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT));
    assert!(premul_ok(&charging_100));
    assert!(changed_in(&empty_base, &charging_100, WRIST_HOME_BATTERY_HIT_RECT) > 0);
    assert_eq!(
        changed_outside(&empty_base, &charging_100, WRIST_HOME_BATTERY_HIT_RECT),
        0,
        "charging 100% overflowed WRIST_HOME_BATTERY_HIT_RECT"
    );

    snap.hovered = Some(WristButtonAction::ToggleBatteryDetail);
    let (hovered, hover_dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(
        hover_dirty,
        DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT)
    );
    assert!(changed_in(&charging_100, &hovered, WRIST_HOME_BATTERY_DIRTY_RECT) > 0);
    assert_eq!(
        changed_outside(&charging_100, &hovered, WRIST_HOME_BATTERY_DIRTY_RECT),
        0
    );

    snap.hovered = None;
    let (restored, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(restored, charging_100);
}

#[test]
fn wired_hmd_shows_fallback_indicator_when_other_device_present_and_tracks_diff() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(clock(12, 34));
    let (all_absent, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    // Wired HMD (slot 0 absent) with left controller present must render fallback `--%`.
    snap.batteries[1] = bat(0.75, false);
    let (wired_home, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT));
    assert!(changed_in(&all_absent, &wired_home, WRIST_HOME_BATTERY_HIT_RECT) > 0);
    assert_eq!(
        changed_outside(&all_absent, &wired_home, WRIST_HOME_BATTERY_DIRTY_RECT),
        0
    );

    // Changing only controller battery level while wired HMD stays absent needs no Home redraw.
    snap.batteries[1] = bat(0.35, true);
    let (_, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(dirty.is_empty());

    // Disconnecting the last remaining device clears the fallback indicator cleanly.
    snap.batteries[1] = DeviceBattery::default();
    let (cleared, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT));
    assert_eq!(cleared, all_absent);
}

#[test]
fn battery_boundary_color_matches_normalized_percent_without_stale_skip() {
    let palette = palette_with("charcoal", false, 1.0);

    // 0.196 and 0.204 both normalize to 20% and must render identically from scratch (warning).
    let mut snap_196 = snapshot(clock(12, 34));
    snap_196.batteries[0] = bat(0.196, false);
    let mut snap_204 = snapshot(clock(12, 34));
    snap_204.batteries[0] = bat(0.204, false);
    let (fresh_196, _, _) = render_with_new(&snap_196, &palette);
    let (fresh_204, _, _) = render_with_new(&snap_204, &palette);
    assert_eq!(
        fresh_196, fresh_204,
        "0.196 and 0.204 both normalize to 20% and must share the same color"
    );

    // Crossing 19% (danger) -> 20% (warning) and 49% (warning) -> 50% (accent) must redraw.
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(clock(12, 34));
    snap.batteries[0] = bat(0.194, false);
    let (frame_19, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

    snap.batteries[0] = bat(0.196, false);
    let (frame_20, dirty_20) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(
        dirty_20,
        DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT)
    );
    assert!(changed_in(&frame_19, &frame_20, WRIST_HOME_BATTERY_DIRTY_RECT) > 0);
    assert_eq!(frame_20, fresh_204);

    snap.batteries[0] = bat(0.494, false);
    let (frame_49, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    snap.batteries[0] = bat(0.504, false);
    let (frame_50, dirty_50) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(
        dirty_50,
        DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT)
    );
    assert!(changed_in(&frame_49, &frame_50, WRIST_HOME_BATTERY_DIRTY_RECT) > 0);
}
