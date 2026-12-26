use crate::common;

use common::palette_with;
use common::wrist_support::{changed_in, changed_outside, clock, render_frame, snapshot};
use domain::{DOCK_BUTTONS, WristButtonAction, WristView, button_px_rect};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

#[test]
fn wrist_add_button_shows_disabled_visual_at_max_window_limit_with_partial_dirty() {
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let add_def = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::AddWindow)
        .expect("AddWindow dock button");
    let add_rect = button_px_rect(add_def);

    for theme in ["charcoal", "paper", "stone", "midnight"] {
        let palette = palette_with(theme, false, 1.0);
        let mut snap = snapshot(WristView::Home, clock(12, 34));
        snap.can_add_window = true;
        let (enabled_frame, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);

        // Reaching 8-window limit sets can_add_window = false -> updates only '+' button rect.
        snap.can_add_window = false;
        let (disabled_frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(
            dirty,
            DirtyRect::from_tuple(add_rect),
            "{theme}: disabling '+' must emit partial dirty rect for '+' button"
        );
        assert!(
            changed_in(&enabled_frame, &disabled_frame, add_rect) > 0,
            "{theme}: disabled '+' button must render visually distinct pixels"
        );
        assert_eq!(
            changed_outside(&enabled_frame, &disabled_frame, add_rect),
            0,
            "{theme}: disabling '+' must not disturb pixels outside '+' button"
        );

        // Hovering disabled '+' must not corrupt other regions; re-enabling restores exact frame.
        snap.can_add_window = true;
        let (reenabled_frame, dirty_back) =
            render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty_back, DirtyRect::from_tuple(add_rect));
        assert_eq!(
            reenabled_frame, enabled_frame,
            "{theme}: toggling can_add_window round-trip must restore exact bits (no alpha drift)"
        );
    }
}
