use crate::common;

use common::{palette_with, premul_ok};
use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarAction, Language,
    RADIAL_DEADZONE_DEFAULT_PX, ThemePalette, bar_button_px_rect, bar_button_px_rect_for,
    fps_chip_px_rect, upper_plate_px_rect,
};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache};

const W: u32 = DESKTOP_BAR_TEX_WIDTH;
const H: u32 = DESKTOP_BAR_TEX_HEIGHT;

fn base_snap(settings_open: bool) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: false,
        settings_open,
        current_monitor_idx: 0,
        monitor_count: 3,
        fps: 30,
        opacity_percent: 100,
        hovered: None,
        pressed: None,
        language: Language::Ja,
        radial_open: false,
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

fn px(frame: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]
}

fn region_has_alpha(frame: &[u8], y0: u32, y1: u32) -> bool {
    (y0..y1).any(|y| (0..W).any(|x| px(frame, x, y)[3] > 0))
}

fn changed_outside(a: &[u8], b: &[u8], dirty: DirtyRect) -> usize {
    let mut n = 0usize;
    for y in 0..H {
        for x in 0..W {
            let inside = x >= dirty.x
                && x < dirty.x + dirty.width
                && y >= dirty.y
                && y < dirty.y + dirty.height;
            if !inside && px(a, x, y) != px(b, x, y) {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn desktop_bar_fixed_640x480_collapsed_is_transparent_below_96_and_expanded_draws_all_themes() {
    assert_eq!((W, H), (640, 480));
    let mut renderer = DesktopBarRenderer::new();
    let mut fonts = FontCache::new();

    for theme in ["charcoal", "paper", "stone", "midnight"] {
        for reduce in [false, true] {
            let pal = palette_with(theme, reduce, 1.0);
            let (collapsed, dirty_c) = render(&mut renderer, &base_snap(false), &pal, &mut fonts);
            assert_eq!(dirty_c, DirtyRect::full(W, H));
            assert!(
                premul_ok(&collapsed),
                "{theme} reduce={reduce} collapsed premul"
            );
            assert!(region_has_alpha(&collapsed, 0, 96), "upper bar must draw");
            assert!(
                !region_has_alpha(&collapsed, 96, H),
                "{theme} reduce={reduce}: collapsed lower region y>=96 must be 100% transparent"
            );

            let (expanded, dirty_e) = render(&mut renderer, &base_snap(true), &pal, &mut fonts);
            assert_eq!(dirty_e, DirtyRect::full(W, H));
            assert!(
                premul_ok(&expanded),
                "{theme} reduce={reduce} expanded premul"
            );
            assert!(
                region_has_alpha(&expanded, 96, 306),
                "{theme} reduce={reduce}: expanded popover must draw in y=96..306"
            );
            assert!(
                !region_has_alpha(&expanded, 306, H),
                "{theme} reduce={reduce}: slimmed popover lower region y>=306 must be transparent"
            );
            assert_ne!(collapsed, expanded);
        }
    }
}

#[test]
fn desktop_bar_hover_press_and_slider_round_trips_do_not_accumulate_alpha_and_emit_partial_dirty() {
    let pal = palette_with("charcoal", false, 1.0);
    let mut renderer = DesktopBarRenderer::new();
    let mut fonts = FontCache::new();

    let mut snap = base_snap(true);
    let (base, dirty0) = render(&mut renderer, &snap, &pal, &mut fonts);
    assert_eq!(dirty0, DirtyRect::full(W, H));

    // Identical snapshot -> empty DirtyRect.
    let (same, dirty_same) = render(&mut renderer, &snap, &pal, &mut fonts);
    assert!(dirty_same.is_empty());
    assert_eq!(same, base);

    // 20 round-trips of button hover & press must emit partial DirtyRect and restore exact bits.
    for cycle in 0..20 {
        for action in [
            DesktopBarAction::ToggleLock,
            DesktopBarAction::DeleteWindow,
            DesktopBarAction::MonitorSwitch,
            DesktopBarAction::SetFps(60),
        ] {
            snap.hovered = Some(action);
            let (hovered, d_hov) = render(&mut renderer, &snap, &pal, &mut fonts);
            assert!(
                !d_hov.is_empty() && d_hov != DirtyRect::full(W, H),
                "cycle {cycle} {action:?} hover must be partial"
            );
            assert_ne!(hovered, base);
            assert_eq!(changed_outside(&base, &hovered, d_hov), 0);

            snap.pressed = Some(action);
            let (pressed, d_pre) = render(&mut renderer, &snap, &pal, &mut fonts);
            assert!(
                !d_pre.is_empty() && d_pre != DirtyRect::full(W, H),
                "cycle {cycle} {action:?} press must be partial"
            );
            assert_ne!(pressed, hovered);
            assert_eq!(changed_outside(&hovered, &pressed, d_pre), 0);

            snap.hovered = None;
            snap.pressed = None;
            let (restored, d_res) = render(&mut renderer, &snap, &pal, &mut fonts);
            assert!(!d_res.is_empty() && d_res != DirtyRect::full(W, H));
            assert_eq!(
                restored, base,
                "cycle {cycle} {action:?} alpha drift detected"
            );
        }
    }

    // 20 round-trips of opacity slider 100% -> 10% -> 55% -> 100% emit partial DirtyRect & zero drift.
    for cycle in 0..20 {
        for pct in [10_u8, 55, 100] {
            snap.opacity_percent = pct;
            let (frame, d_sl) = render(&mut renderer, &snap, &pal, &mut fonts);
            assert!(
                !d_sl.is_empty() && d_sl != DirtyRect::full(W, H),
                "cycle {cycle} slider {pct}% must be partial"
            );
            if pct == 100 {
                assert_eq!(frame, base, "cycle {cycle} slider round-trip alpha drift");
            }
        }
    }

    // Invalidate forces a full redraw.
    renderer.invalidate();
    let (_, d_inv) = render(&mut renderer, &snap, &pal, &mut fonts);
    assert_eq!(d_inv, DirtyRect::full(W, H));
    assert!(bar_button_px_rect(DesktopBarAction::ToggleLock).is_some());
    assert_eq!(upper_plate_px_rect(3).2, 380);
    assert!(bar_button_px_rect_for(DesktopBarAction::MonitorSwitch, 3).is_some());
    assert!(fps_chip_px_rect(0).is_some());
}
