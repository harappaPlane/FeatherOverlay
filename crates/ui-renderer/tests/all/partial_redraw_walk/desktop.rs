use domain::{DESKTOP_FPS_PRESETS, DesktopBarAction, Language, MAX_MONITORS};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache};

use crate::common::{palette_with, premul_ok};
use crate::partial_redraw_walk_tests::{Lcg, changed_outside};

fn random_action(rng: &mut Lcg) -> DesktopBarAction {
    match rng.below(6) {
        0 => DesktopBarAction::ToggleLock,
        1 => DesktopBarAction::ToggleSettings,
        2 => DesktopBarAction::DeleteWindow,
        3 => DesktopBarAction::MonitorSwitch,
        4 => DesktopBarAction::SetFps(rng.pick(&DESKTOP_FPS_PRESETS)),
        _ => DesktopBarAction::SetOpacityPercent(rng.pick(&[10_u8, 50, 90, 100])),
    }
}

fn random_snapshot(rng: &mut Lcg) -> DesktopBarRenderSnapshot {
    let monitor_count = 1 + rng.below(MAX_MONITORS);
    let radial_open = monitor_count >= 2 && rng.bool();
    let radial_selected = if radial_open && rng.bool() {
        Some(rng.below(monitor_count))
    } else {
        None
    };
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: rng.bool(),
        settings_open: !radial_open && rng.bool(),
        current_monitor_idx: rng.below(monitor_count),
        monitor_count,
        fps: rng.pick(&DESKTOP_FPS_PRESETS),
        opacity_percent: 10 + rng.below(91) as u8,
        hovered: if rng.bool() {
            Some(random_action(rng))
        } else {
            None
        },
        pressed: if rng.bool() {
            Some(random_action(rng))
        } else {
            None
        },
        language: rng.pick(&[Language::Ja, Language::En]),
        radial_open,
        radial_selected,
        radial_deadzone_px: rng.pick(&[20_u32, 56, 96, 120]),
    }
}

#[test]
fn desktop_bar_random_walk_matches_full_redraw_and_confines_changes_to_dirty() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut incremental = DesktopBarRenderer::new();
    let mut reference = DesktopBarRenderer::new();
    let mut rng = Lcg::new(0xD35C_70C8_2468_ACE0);
    let (w, h) = (640_u32, 480_u32);
    let full = DirtyRect::full(w, h);
    let mut prev: Option<Vec<u8>> = None;
    let mut partial_hits = 0usize;

    for step in 0..48 {
        let snap = random_snapshot(&mut rng);
        let (dirty, frame) = {
            let out = incremental.render(&snap, &palette, &mut fonts);
            (out.dirty, out.pixels_rgba_pm.to_vec())
        };
        assert!(premul_ok(&frame), "desktop step {step}: premultiplied");
        reference.invalidate();
        let full_out = reference.render(&snap, &palette, &mut fonts);
        assert_eq!(
            frame.as_slice(),
            full_out.pixels_rgba_pm,
            "desktop step {step}: incremental != full"
        );
        if let Some(prev) = &prev {
            assert_eq!(
                changed_outside(prev, &frame, w, h, dirty),
                0,
                "desktop step {step}: changed outside dirty {dirty:?}"
            );
        }
        if !dirty.is_empty() && dirty != full {
            partial_hits += 1;
        }
        prev = Some(frame);
    }
    assert!(partial_hits > 0, "desktop partial dirty never fired");
}
