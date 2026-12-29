use crate::common;

use common::foreground_support::bar_changed_in;
use common::{palette_with, premul_ok};
use domain::{
    BAR4_MONITOR_BUTTON_PX, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarAction,
    Language, RADIAL_CENTER_PX, RADIAL_DEADZONE_DEFAULT_PX, RADIAL_OUTER_RADIUS_PX, ThemePalette,
};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache};

const W: u32 = DESKTOP_BAR_TEX_WIDTH;
const H: u32 = DESKTOP_BAR_TEX_HEIGHT;

fn snap_base(monitor_count: usize, radial_open: bool) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: false,
        settings_open: false,
        current_monitor_idx: 0,
        monitor_count,
        fps: 60,
        opacity_percent: 100,
        hovered: None,
        pressed: None,
        language: Language::Ja,
        radial_open,
        radial_selected: None,
        radial_deadzone_px: RADIAL_DEADZONE_DEFAULT_PX,
    }
}

fn render(
    r: &mut DesktopBarRenderer,
    snap: &DesktopBarRenderSnapshot,
    pal: &ThemePalette,
    fonts: &mut FontCache,
) -> (Vec<u8>, DirtyRect) {
    let out = r.render(snap, pal, fonts);
    assert_eq!((out.width, out.height), (W, H));
    assert_eq!(out.pixels_rgba_pm.len(), (W * H * 4) as usize);
    (out.pixels_rgba_pm.to_vec(), out.dirty)
}

fn rect_has_alpha(frame: &[u8], rect: (u32, u32, u32, u32)) -> bool {
    let (rx, ry, rw, rh) = rect;
    (ry..ry + rh).any(|y| (rx..rx + rw).any(|x| frame[((y * W + x) * 4 + 3) as usize] > 0))
}

#[test]
fn upper_bar_switches_between_three_and_four_buttons_with_full_redraw() {
    let pal = palette_with("charcoal", false, 1.0);
    let mut r = DesktopBarRenderer::new();
    let mut fonts = FontCache::new();
    let left_wing = (132, 16, 36, 64);
    let right_wing = (472, 16, 36, 64);

    let (one, d1) = render(&mut r, &snap_base(1, false), &pal, &mut fonts);
    assert_eq!(d1, DirtyRect::full(W, H));
    assert!(!rect_has_alpha(&one, left_wing));
    assert!(!rect_has_alpha(&one, right_wing));
    assert!(!rect_has_alpha(&one, (0, 96, W, H - 96)));

    let (two, d2) = render(&mut r, &snap_base(2, false), &pal, &mut fonts);
    assert_eq!(d2, DirtyRect::full(W, H));
    assert!(rect_has_alpha(&two, left_wing));
    assert!(rect_has_alpha(&two, right_wing));

    // MonitorSwitch visually changes with current_monitor_idx, hover, press, and locked.
    let mut s = snap_base(8, false);
    let (m0, _) = render(&mut r, &s, &pal, &mut fonts);
    s.current_monitor_idx = 1;
    let (m1, _) = render(&mut r, &s, &pal, &mut fonts);
    s.current_monitor_idx = 7;
    let (m7, _) = render(&mut r, &s, &pal, &mut fonts);
    assert!(bar_changed_in(&m0, &m1, BAR4_MONITOR_BUTTON_PX) > 0);
    assert!(bar_changed_in(&m1, &m7, BAR4_MONITOR_BUTTON_PX) > 0);

    s.hovered = Some(DesktopBarAction::MonitorSwitch);
    let (hov, _) = render(&mut r, &s, &pal, &mut fonts);
    s.pressed = Some(DesktopBarAction::MonitorSwitch);
    let (pre, _) = render(&mut r, &s, &pal, &mut fonts);
    assert!(bar_changed_in(&m7, &hov, BAR4_MONITOR_BUTTON_PX) > 0);
    assert!(bar_changed_in(&hov, &pre, BAR4_MONITOR_BUTTON_PX) > 0);

    s.hovered = None;
    s.pressed = None;
    s.locked = true;
    let (locked, _) = render(&mut r, &s, &pal, &mut fonts);
    assert!(bar_changed_in(&m7, &locked, BAR4_MONITOR_BUTTON_PX) > 0);

    // Dropping 8 -> 1 triggers full redraw and clears old wing pixels.
    let (back, db) = render(&mut r, &snap_base(1, false), &pal, &mut fonts);
    assert_eq!(db, DirtyRect::full(W, H));
    assert!(!rect_has_alpha(&back, left_wing));
    assert!(!rect_has_alpha(&back, right_wing));
}

#[test]
fn radial_renders_flat_premultiplied_across_themes_with_transparent_corners() {
    let mut fonts = FontCache::new();
    let (cx, cy) = RADIAL_CENTER_PX;
    let outer_box = (
        (cx - RADIAL_OUTER_RADIUS_PX) as u32,
        (cy - RADIAL_OUTER_RADIUS_PX) as u32,
        (RADIAL_OUTER_RADIUS_PX * 2.0) as u32,
        (RADIAL_OUTER_RADIUS_PX * 2.0) as u32,
    );

    for theme in ["charcoal", "paper", "stone", "midnight"] {
        for reduce in [false, true] {
            let pal = palette_with(theme, reduce, 1.0);
            let mut r = DesktopBarRenderer::new();
            let mut snap = snap_base(4, true);
            snap.radial_selected = Some(0);
            let (frame, dirty) = render(&mut r, &snap, &pal, &mut fonts);
            assert_eq!(dirty, DirtyRect::full(W, H));
            assert!(premul_ok(&frame), "{theme} reduce={reduce} premul");
            assert!(rect_has_alpha(&frame, outer_box));

            // Corners far outside the outer circle stay 100% transparent.
            for corner in [(0, 0, 48, 48), (W - 48, 0, 48, 48), (0, H - 48, 48, 48)] {
                assert!(
                    !rect_has_alpha(&frame, corner),
                    "{theme} reduce={reduce} corner {corner:?}"
                );
            }
            assert!(!rect_has_alpha(&frame, (W - 48, H - 48, 48, 48)));
        }
    }
}

#[test]
fn radial_visuals_distinguish_selection_current_monitor_count_and_deadzone() {
    let pal = palette_with("charcoal", false, 1.0);
    let mut r = DesktopBarRenderer::new();
    let mut fonts = FontCache::new();

    // Deadzone (None) vs each sector (0..4) + clockwise quadrant orientation.
    let mut snap = snap_base(4, true);
    let (none_frame, _) = render(&mut r, &snap, &pal, &mut fonts);
    let quadrants = [
        (296, 100, 48, 48), // 12 o'clock (sector 0)
        (412, 216, 48, 48), // 3 o'clock (sector 1)
        (296, 332, 48, 48), // 6 o'clock (sector 2)
        (180, 216, 48, 48), // 9 o'clock (sector 3)
    ];
    for idx in 0..4 {
        snap.radial_selected = Some(idx);
        let (f, _) = render(&mut r, &snap, &pal, &mut fonts);
        let hit = bar_changed_in(&none_frame, &f, quadrants[idx]);
        assert!(hit > 0, "sector {idx} must light up its quadrant");
        for (q_idx, &rect) in quadrants.iter().enumerate() {
            if q_idx != idx {
                assert!(
                    hit > bar_changed_in(&none_frame, &f, rect),
                    "s{idx} q{q_idx}"
                );
            }
        }
    }

    // Current monitor index changes visual output.
    snap.radial_selected = None;
    snap.current_monitor_idx = 0;
    let (cur0, _) = render(&mut r, &snap, &pal, &mut fonts);
    snap.current_monitor_idx = 1;
    let (cur1, _) = render(&mut r, &snap, &pal, &mut fonts);
    assert_ne!(cur0, cur1);

    // Monitor count changes visual output (2, 4, 8).
    let mut by_count = Vec::new();
    for count in [2_usize, 4, 8] {
        snap.monitor_count = count;
        snap.current_monitor_idx = 0;
        let (f, _) = render(&mut r, &snap, &pal, &mut fonts);
        for prev in &by_count {
            assert_ne!(&f, prev, "monitor_count {count} must differ");
        }
        by_count.push(f);
    }

    // Deadzone radius distinguishes 20, 56, 120 and clamps out-of-range values.
    snap.monitor_count = 4;
    snap.radial_deadzone_px = 20;
    let (dz20, _) = render(&mut r, &snap, &pal, &mut fonts);
    snap.radial_deadzone_px = 56;
    let (dz56, _) = render(&mut r, &snap, &pal, &mut fonts);
    snap.radial_deadzone_px = 120;
    let (dz120, _) = render(&mut r, &snap, &pal, &mut fonts);
    assert_ne!(dz20, dz56);
    assert_ne!(dz56, dz120);
    assert_ne!(dz20, dz120);

    snap.radial_deadzone_px = 5;
    let (dz_low, _) = render(&mut r, &snap, &pal, &mut fonts);
    assert_eq!(dz_low, dz20);
    snap.radial_deadzone_px = 250;
    let (dz_high, _) = render(&mut r, &snap, &pal, &mut fonts);
    assert_eq!(dz_high, dz120);
}
