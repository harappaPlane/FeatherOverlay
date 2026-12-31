use crate::common::palette_with;
use crate::common::premul_ok;
use crate::common::wrist_support::{
    changed_in, changed_outside, clock, pixel, render_frame, snapshot,
};
use domain::{DeviceBattery, WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_HOME_BATTERY_HIT_RECT};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

use super::support::{bat, count_tint};

#[test]
fn battery_has_no_dot_and_colors_percent_text_by_level() {
    let hit = WRIST_HOME_BATTERY_HIT_RECT;
    let (fx, fy, fw, fh) = hit;
    let cy = fy + fh / 2;
    let dot = (fx + 14, cy);
    let text_rect = (fx + 34, fy, fw - 34, fh);
    let battery_dirty = DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT);

    for theme in ["charcoal", "paper"] {
        let palette = palette_with(theme, false, 1.0);
        let mut renderer = WristRenderer::new();
        let mut fonts = FontCache::new();
        let mut snap = snapshot(clock(12, 34));
        let (empty, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

        snap.batteries[0] = bat(0.68, false);
        let (normal, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, battery_dirty, "{theme}: 68% dirty rect");
        assert_eq!(
            pixel(&normal, dot.0, dot.1),
            pixel(&empty, dot.0, dot.1),
            "{theme}: 68% old dot position changed"
        );
        assert_eq!(
            changed_outside(&empty, &normal, hit),
            0,
            "{theme}: 68% overflow"
        );
        assert!(
            count_tint(&normal, text_rect, palette.text_primary) > 0,
            "{theme}: 68% must use text_primary"
        );
        for wrong in [palette.accent, palette.danger, palette.warning] {
            assert_eq!(
                count_tint(&normal, hit, wrong),
                0,
                "{theme}: 68% unexpected tint {wrong:?}"
            );
        }

        snap.batteries[0] = bat(0.35, false);
        let (warn, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, battery_dirty, "{theme}: 35% dirty rect");
        assert_eq!(
            pixel(&warn, dot.0, dot.1),
            pixel(&empty, dot.0, dot.1),
            "{theme}: 35% old dot position changed"
        );
        assert_eq!(
            changed_outside(&empty, &warn, hit),
            0,
            "{theme}: 35% overflow"
        );
        assert!(
            count_tint(&warn, text_rect, palette.warning) > 0,
            "{theme}: 35% must use warning color"
        );

        snap.batteries[0] = bat(0.15, false);
        let (low, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, battery_dirty, "{theme}: 15% dirty rect");
        assert_eq!(
            pixel(&low, dot.0, dot.1),
            pixel(&empty, dot.0, dot.1),
            "{theme}: 15% old dot position changed"
        );
        assert_eq!(
            changed_outside(&empty, &low, hit),
            0,
            "{theme}: 15% overflow"
        );
        assert!(
            count_tint(&low, text_rect, palette.danger) > 0,
            "{theme}: 15% must use danger color"
        );

        snap.batteries[0] = DeviceBattery::default();
        snap.batteries[1] = bat(0.75, false);
        let (wired, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, battery_dirty, "{theme}: --% dirty rect");
        assert_eq!(
            pixel(&wired, dot.0, dot.1),
            pixel(&empty, dot.0, dot.1),
            "{theme}: --% old dot position changed"
        );
        assert_eq!(
            changed_outside(&empty, &wired, hit),
            0,
            "{theme}: --% overflow"
        );
        assert!(
            changed_in(&empty, &wired, text_rect) > 0,
            "{theme}: --% fallback text missing"
        );

        snap.batteries[0] = bat(1.0, true);
        snap.batteries[1] = DeviceBattery::default();
        let (charging, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, battery_dirty, "{theme}: 100% charging dirty rect");
        assert_eq!(
            pixel(&charging, dot.0, dot.1),
            pixel(&empty, dot.0, dot.1),
            "{theme}: 100% old dot position changed"
        );
        assert_eq!(
            changed_outside(&empty, &charging, hit),
            0,
            "{theme}: charging overflowed battery hit rect"
        );
        assert!(
            changed_in(&empty, &charging, hit) > 0,
            "{theme}: charging drew nothing"
        );
        assert!(
            count_tint(&charging, text_rect, palette.text_primary) > 0,
            "{theme}: charging 100% text must use text_primary"
        );
        assert!(
            count_tint(&charging, hit, palette.charging) > 0,
            "{theme}: charging bolt missing"
        );
        assert!(premul_ok(&charging), "{theme}: non-premultiplied frame");
    }
}
