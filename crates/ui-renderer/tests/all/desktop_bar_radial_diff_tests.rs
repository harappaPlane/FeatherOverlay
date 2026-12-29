use crate::common;

use common::palette_with;
use domain::{
    AppConfig, AppState, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, Hand, InteractionMode,
    Language, MonitorLayout, MonitorRect, RADIAL_DEADZONE_DEFAULT_PX, RADIAL_DIRTY_RECT_PX,
    new_command_buffer,
};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache};

const W: u32 = DESKTOP_BAR_TEX_WIDTH;
const H: u32 = DESKTOP_BAR_TEX_HEIGHT;

fn radial_snap(monitor_count: usize, selected: Option<usize>) -> DesktopBarRenderSnapshot {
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
        radial_open: true,
        radial_selected: selected,
        radial_deadzone_px: RADIAL_DEADZONE_DEFAULT_PX,
    }
}

fn changed_outside(a: &[u8], b: &[u8], dirty: DirtyRect) -> usize {
    let mut n = 0usize;
    for y in 0..H {
        for x in 0..W {
            let inside = x >= dirty.x
                && x < dirty.x + dirty.width
                && y >= dirty.y
                && y < dirty.y + dirty.height;
            let i = ((y * W + x) * 4) as usize;
            if !inside && a[i..i + 4] != b[i..i + 4] {
                n += 1;
            }
        }
    }
    n
}

fn render_fresh(
    snap: &DesktopBarRenderSnapshot,
    pal: &domain::ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let mut r = DesktopBarRenderer::new();
    r.render(snap, pal, fonts).pixels_rgba_pm.to_vec()
}

fn is_bounded_near_radial(dirty: DirtyRect) -> bool {
    let (rx, ry, rw, rh) = RADIAL_DIRTY_RECT_PX;
    let pad = 24_u32;
    dirty.x >= rx.saturating_sub(pad)
        && dirty.y >= ry.saturating_sub(pad)
        && dirty.x + dirty.width <= (rx + rw + pad).min(W)
        && dirty.y + dirty.height <= (ry + rh + pad).min(H)
}

#[test]
fn radial_diff_partial_on_selection_and_current_monitor_full_on_structural_changes() {
    let pal = palette_with("charcoal", false, 1.0);
    let mut r = DesktopBarRenderer::new();
    let mut fonts = FontCache::new();
    let full = DirtyRect::full(W, H);

    let mut snap = radial_snap(4, None);
    let (base, d0) = {
        let out = r.render(&snap, &pal, &mut fonts);
        (out.pixels_rgba_pm.to_vec(), out.dirty)
    };
    assert_eq!(d0, full);

    // Identical snapshot -> empty DirtyRect.
    let same = r.render(&snap, &pal, &mut fonts);
    assert!(same.dirty.is_empty());

    // Selection round-trips emit partial DirtyRect bounded near RADIAL_DIRTY_RECT_PX.
    let mut prev = base.clone();
    for cycle in 0..10 {
        for next_sel in [Some(0), Some(1), Some(3), None] {
            snap.radial_selected = next_sel;
            let (frame, dirty) = {
                let out = r.render(&snap, &pal, &mut fonts);
                (out.pixels_rgba_pm.to_vec(), out.dirty)
            };
            assert!(
                !dirty.is_empty() && dirty != full,
                "cycle {cycle} sel={next_sel:?} must be partial: {dirty:?}"
            );
            assert!(is_bounded_near_radial(dirty), "dirty too wide: {dirty:?}");
            assert_eq!(changed_outside(&prev, &frame, dirty), 0);
            assert_eq!(frame, render_fresh(&snap, &pal, &mut fonts));
            if next_sel.is_none() {
                assert_eq!(frame, base, "cycle {cycle} drift");
            }
            prev = frame;
        }
    }

    // Current monitor change while radial is open emits partial DirtyRect.
    snap.current_monitor_idx = 2;
    let (cur_frame, cur_dirty) = {
        let out = r.render(&snap, &pal, &mut fonts);
        (out.pixels_rgba_pm.to_vec(), out.dirty)
    };
    assert!(!cur_dirty.is_empty() && cur_dirty != full);
    assert_eq!(changed_outside(&prev, &cur_frame, cur_dirty), 0);
    assert_eq!(cur_frame, render_fresh(&snap, &pal, &mut fonts));

    // Structural changes force full redraw.
    snap.monitor_count = 3;
    snap.current_monitor_idx = 0;
    assert_eq!(r.render(&snap, &pal, &mut fonts).dirty, full);

    snap.radial_deadzone_px = 80;
    assert_eq!(r.render(&snap, &pal, &mut fonts).dirty, full);

    snap.radial_open = false;
    assert_eq!(r.render(&snap, &pal, &mut fonts).dirty, full);

    snap.radial_open = true;
    assert_eq!(r.render(&snap, &pal, &mut fonts).dirty, full);
}

#[test]
fn snapshot_from_state_reflects_active_monitor_radial_only() {
    let mut cfg = AppConfig::default();
    cfg.input.radial_deadzone_px = 72;
    let layout = MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 2560,
            height: 1440,
            is_primary: false,
        },
    ]);
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    let pose = state.keyboard_pose;
    state.add_window(pose, &mut cmds);
    state.add_window(pose, &mut cmds);

    // Pre-open hold (radial_open: false).
    state.mode = InteractionMode::MonitorRadial {
        hand: Hand::Right,
        window_id: 0,
        press_start_ms: 10,
        radial_open: false,
        selected: None,
        radial_pose: pose,
    };
    let hold_snap = DesktopBarRenderSnapshot::from_state(&state, 0).expect("win 0");
    assert!(!hold_snap.radial_open);
    assert_eq!(hold_snap.radial_selected, None);
    assert_eq!(hold_snap.radial_deadzone_px, 72);

    // Open radial on window 0 hides settings_open and leaves window 1 inactive.
    state.popover = domain::DesktopBarPopover::WindowSettings(0);
    state.mode = InteractionMode::MonitorRadial {
        hand: Hand::Right,
        window_id: 0,
        press_start_ms: 10,
        radial_open: true,
        selected: Some(1),
        radial_pose: pose,
    };
    let s0 = DesktopBarRenderSnapshot::from_state(&state, 0).expect("win 0");
    assert!(s0.radial_open);
    assert_eq!(s0.radial_selected, Some(1));
    assert!(!s0.settings_open);
    assert_eq!(s0.radial_deadzone_px, 72);

    let s1 = DesktopBarRenderSnapshot::from_state(&state, 1).expect("win 1");
    assert!(!s1.radial_open);
    assert_eq!(s1.radial_selected, None);
    assert_eq!(s1.radial_deadzone_px, 72);
}
