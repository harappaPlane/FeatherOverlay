use crate::common;

use common::wrist_support::{changed_in, changed_outside, clock, pixel, render_frame, snapshot};
use common::{palette_with, premul_ok};
use domain::{WRIST_CLOCK_DIRTY_RECT, WristButtonAction};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

mod battery;
mod support;

#[test]
fn dock_active_uses_centered_circle_fill_without_bottom_dot() {
    let action = WristButtonAction::ToggleSettings;
    let target = support::dock_rect(action);
    let cx = target.0 + target.2 / 2;
    let cy = target.1 + target.3 / 2;
    assert_eq!((cx, cy), (461, 372));

    for theme in ["charcoal", "paper"] {
        let palette = palette_with(theme, false, 1.0);
        let mut renderer = WristRenderer::new();
        let mut fonts = FontCache::new();
        let mut snap = snapshot(clock(12, 34));
        snap.settings_visible = false;
        let (inactive, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

        snap.settings_visible = true;
        let (active, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, DirtyRect::from_tuple(target), "{theme}");
        assert_eq!(changed_outside(&inactive, &active, target), 0, "{theme}");

        let dot_rect = (cx - 6, 401, 12, 7);
        assert_eq!(
            changed_in(&inactive, &active, dot_rect),
            0,
            "{theme}: old bottom dot region changed"
        );
        assert!(
            !support::has_full_color(&active, dot_rect, palette.accent),
            "{theme}: bottom accent dot is still drawn"
        );

        for (px, py) in [(cx - 21, cy), (cx, cy - 22)] {
            let filled = pixel(&active, px, py);
            assert_ne!(
                pixel(&inactive, px, py),
                filled,
                "{theme}: centered circle fill missing at ({px}, {py})"
            );
            assert_ne!(
                filled,
                [
                    palette.accent.r(),
                    palette.accent.g(),
                    palette.accent.b(),
                    255
                ],
                "{theme}: active fill must be translucent, not solid accent"
            );
        }
        assert!(
            support::has_full_color(&active, target, palette.accent),
            "{theme}: active icon lost accent pixels"
        );
        assert!(premul_ok(&active), "{theme}: non-premultiplied frame");
    }
}

#[test]
fn dock_active_hover_differs_from_active_only() {
    let action = WristButtonAction::ToggleSettings;
    let target = support::dock_rect(action);
    let target_dirty = DirtyRect::from_tuple(target);

    for theme in ["charcoal", "paper"] {
        let palette = palette_with(theme, false, 1.0);
        let mut renderer = WristRenderer::new();
        let mut fonts = FontCache::new();
        let mut snap = snapshot(clock(12, 34));
        snap.settings_visible = true;
        let (active_only, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

        snap.hovered = Some(action);
        let (active_hover, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, target_dirty, "{theme}: hover dirty rect");
        assert!(
            changed_in(&active_only, &active_hover, target) > 200,
            "{theme}: active+hover must differ significantly from active-only"
        );
        assert_eq!(
            changed_outside(&active_only, &active_hover, target),
            0,
            "{theme}: hover changed pixels outside button"
        );

        snap.hovered = None;
        snap.pressed = Some(action);
        let (active_pressed, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, target_dirty, "{theme}: pressed dirty rect");
        assert!(
            changed_in(&active_only, &active_pressed, target) > 200,
            "{theme}: active+pressed must differ significantly from active-only"
        );
        assert_eq!(
            changed_outside(&active_only, &active_pressed, target),
            0,
            "{theme}: pressed changed pixels outside button"
        );
        assert!(
            changed_in(&active_hover, &active_pressed, target) > 0,
            "{theme}: pressed layer must differ from hovered layer"
        );
        assert!(
            premul_ok(&active_pressed),
            "{theme}: non-premultiplied frame"
        );
    }
}

#[test]
fn clock_colon_and_hours_stay_fixed_when_minute_changes() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let left_region = (0, 80, 260, 120);
    let minute_region = (260, 80, 252, 120);
    let pairs = [
        ((15, 41), (15, 42)),
        ((12, 11), (12, 48)),
        ((12, 0), (12, 59)),
    ];

    for ((h0, m0), (h1, m1)) in pairs {
        let a = render_frame(
            &mut renderer,
            &snapshot(clock(h0, m0)),
            &palette,
            &mut fonts,
        )
        .0;
        let (b, dirty) = render_frame(
            &mut renderer,
            &snapshot(clock(h1, m1)),
            &palette,
            &mut fonts,
        );
        assert_eq!(dirty, DirtyRect::from_tuple(WRIST_CLOCK_DIRTY_RECT));
        assert_eq!(
            changed_in(&a, &b, left_region),
            0,
            "{h0:02}:{m0:02}->{h1:02}:{m1:02}: hour+colon must stay fixed"
        );
        assert!(
            changed_in(&a, &b, minute_region) > 0,
            "{h0:02}:{m0:02}->{h1:02}:{m1:02}: minute region must change"
        );
        assert_eq!(
            changed_outside(&a, &b, WRIST_CLOCK_DIRTY_RECT),
            0,
            "{h0:02}:{m0:02}->{h1:02}:{m1:02}: changed outside clock dirty rect"
        );
        assert!(premul_ok(&b));
    }
}
