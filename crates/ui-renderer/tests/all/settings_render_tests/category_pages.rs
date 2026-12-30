use crate::common::palette_with;

use super::support::{
    as_u32_rect, builtin_swatches, make_state, monitors, rect_has_visible, render_settings,
};
use domain::settings::SettingsCategory;
use domain::{ALL_SETTINGS_CATEGORIES, Language, SETTINGS_CONTENT_VIEWPORT};
use ui_renderer::{FontCache, SettingsRenderer};

#[test]
fn all_seven_categories_render_in_both_languages_with_content() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let (vx, vy, vw, vh) = as_u32_rect(SETTINGS_CONTENT_VIEWPORT);
    let mut rendered = 0usize;

    for language in [Language::Ja, Language::En] {
        for category in ALL_SETTINGS_CATEGORIES {
            let mut renderer = SettingsRenderer::new();
            let mut state = make_state(category, language, &monitors(1));
            let (frame, dirty) = render_settings!(
                &mut renderer,
                &mut state,
                &swatches,
                &blocked,
                &palette,
                &mut fonts
            );
            assert_eq!(
                dirty,
                ui_renderer::DirtyRect::full(1024, 728),
                "{category:?}/{language:?}"
            );
            assert!(
                rect_has_visible(&frame, vx, vy, vx + vw, vy + vh),
                "{category:?}/{language:?}: content pane is empty"
            );
            assert!(
                rect_has_visible(&frame, 0, 0, 224, 660),
                "{category:?}/{language:?}: sidebar is empty"
            );
            rendered += 1;
        }
    }
    assert_eq!(rendered, 14);
}

#[test]
fn switching_category_redraws_and_changes_pixels() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Ui, Language::En, &monitors(1));
    let (ui_frame, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert_eq!(renderer.render_count(), 1);

    for (idx, category) in ALL_SETTINGS_CATEGORIES.into_iter().enumerate().skip(1) {
        state.settings.active_category = category;
        let (frame, dirty) = render_settings!(
            &mut renderer,
            &mut state,
            &swatches,
            &blocked,
            &palette,
            &mut fonts
        );
        assert!(!dirty.is_empty(), "{category:?} switch must dirty");
        assert_ne!(frame, ui_frame, "{category:?} must differ from Ui");
        assert_eq!(
            renderer.render_count(),
            1 + idx as u64,
            "{category:?} render count"
        );
    }
}

#[test]
fn sidebar_category_rows_all_fit_inside_main_window() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Ui, Language::Ja, &monitors(1));
    let (frame, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );

    for category in ALL_SETTINGS_CATEGORIES {
        let rect = as_u32_rect(domain::settings::sidebar_category_rect(category));
        assert!(rect.1 + rect.3 <= 660, "{category:?} overflows main area");
        assert!(
            rect_has_visible(&frame, rect.0, rect.1, rect.0 + rect.2, rect.1 + rect.3),
            "{category:?} sidebar row has no visible pixels"
        );
    }
}
