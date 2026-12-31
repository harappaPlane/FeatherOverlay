use crate::common;

use common::palette_with;
use common::wrist_support::{clock, render_frame};
use domain::{AppConfig, AppState, MonitorLayout};
use ui_renderer::{DirtyRect, FontCache, WristRenderSnapshot, WristRenderer};

#[test]
fn wrist_ignores_block_vr_input_after_quick_settings_removal() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let clock_key = clock(12, 34);
    let mut state = AppState::new(AppConfig::default(), MonitorLayout::default());
    state.config.input.block_vr_input = false;
    let snap = WristRenderSnapshot::from_state(&state, clock_key);
    let (base, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 424));
    assert_eq!(renderer.render_count(), 1);

    for cycle in 0..3 {
        state.config.input.block_vr_input = true;
        let enabled_snap = WristRenderSnapshot::from_state(&state, clock_key);
        assert_eq!(
            enabled_snap, snap,
            "cycle {cycle}: snapshot must ignore toggle"
        );
        let (enabled, dirty) = render_frame(&mut renderer, &enabled_snap, &palette, &mut fonts);
        assert!(
            dirty.is_empty(),
            "cycle {cycle}: block_vr_input must not dirty the wrist overlay"
        );
        assert_eq!(
            enabled, base,
            "cycle {cycle}: block_vr_input changed pixels"
        );

        state.config.input.block_vr_input = false;
        let disabled_snap = WristRenderSnapshot::from_state(&state, clock_key);
        let (disabled, dirty) = render_frame(&mut renderer, &disabled_snap, &palette, &mut fonts);
        assert!(
            dirty.is_empty(),
            "cycle {cycle}: clearing block_vr_input must not dirty the wrist overlay"
        );
        assert_eq!(disabled, base, "cycle {cycle}: wrist drifted after toggle");
    }
    assert_eq!(renderer.render_count(), 1);
}
