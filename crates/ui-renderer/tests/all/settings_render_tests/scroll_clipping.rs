use crate::common::palette_with;

use super::support::{
    HEIGHT, WIDTH, as_u32_rect, builtin_swatches, changed_in, make_state, monitors,
    rect_has_visible, rect_is_transparent, render_settings,
};
use domain::settings::{SettingsCategory, max_scroll_offset};
use domain::{Language, SETTINGS_CONTENT_VIEWPORT};
use ui_renderer::{FontCache, SettingsRenderer};

#[test]
fn max_scroll_clips_content_and_keeps_gap_and_ornament_clean() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Input, Language::En, &monitors(1));
    let (top, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    let max_scroll = max_scroll_offset(
        SettingsCategory::Input,
        swatches.len(),
        state.monitor_layout.monitors.len(),
        blocked.len(),
        &state.config,
    );
    assert!(max_scroll > 0.0, "Input page must be scrollable");

    state.settings.scroll_offset = max_scroll;
    let (scrolled, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    let content = as_u32_rect(SETTINGS_CONTENT_VIEWPORT);
    assert!(
        changed_in(&top, &scrolled, content) > 0,
        "max scroll must move content"
    );
    assert!(
        rect_is_transparent(&scrolled, 0, 660, WIDTH, 680),
        "gap must stay transparent at max scroll"
    );
    assert_eq!(
        changed_in(&top, &scrolled, (0, 680, WIDTH, HEIGHT - 680)),
        0,
        "ornament must not change while scrolling"
    );
    assert_eq!(
        changed_in(&top, &scrolled, (0, 0, 224, 660)),
        0,
        "sidebar must not change while scrolling"
    );
    assert!(rect_has_visible(
        &scrolled,
        content.0,
        content.1,
        content.0 + content.2,
        content.1 + content.3
    ));
}
