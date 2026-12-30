use crate::common::palette_with;

use super::support::{
    as_u32_rect, builtin_swatches, changed_in, group_rect, make_state, monitors, render_settings,
};
use domain::Language;
use domain::settings::{SETTINGS_FOOTER_HEIGHT, SettingsCategory, SettingsRect, setting_row_rect};
use ui_renderer::{FontCache, SettingsRenderer};

fn footer_rect(card: SettingsRect) -> SettingsRect {
    SettingsRect {
        x: card.x,
        y: card.y + card.h,
        w: card.w,
        h: SETTINGS_FOOTER_HEIGHT,
    }
}

#[test]
fn reduce_transparency_disables_panel_opacity_and_adds_footer_note() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Ui, Language::En, &monitors(1));
    let (base, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    let card = group_rect(&state, SettingsCategory::Ui, 0, 4, 1, 0);
    let opacity_row = as_u32_rect(setting_row_rect(card, 2));
    let footer = as_u32_rect(footer_rect(card));

    state.config.ui.reduce_transparency = true;
    let (reduced, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert!(changed_in(&base, &reduced, opacity_row) > 0, "opacity row");
    assert!(
        changed_in(&base, &reduced, footer) > 0,
        "reduce note footer"
    );
}

#[test]
fn wrist_disabled_renders_warning_footer_inside_content() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Wrist, Language::Ja, &monitors(1));
    let (enabled, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    let card = group_rect(&state, SettingsCategory::Wrist, 0, 4, 1, 0);
    let footer = as_u32_rect(footer_rect(card));

    state.config.wrist.enabled = false;
    let (disabled, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert!(
        changed_in(&enabled, &disabled, footer) > 0,
        "warning footer"
    );
}

#[test]
fn keyboard_repeat_disabled_grays_delay_interval_and_interval_text_updates() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Keyboard, Language::En, &monitors(1));
    let (base, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    let card = group_rect(&state, SettingsCategory::Keyboard, 1, 4, 1, 0);
    let delay_row = as_u32_rect(setting_row_rect(card, 2));
    let interval_row = as_u32_rect(setting_row_rect(card, 3));

    state.config.keyboard.repeat_interval_ms = 100;
    let (faster, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert!(
        changed_in(&base, &faster, interval_row) > 0,
        "interval ms text must update"
    );

    state.config.keyboard.repeat_enabled = false;
    let (disabled, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert!(changed_in(&faster, &disabled, delay_row) > 0, "delay row");
    assert!(
        changed_in(&faster, &disabled, interval_row) > 0,
        "interval row"
    );
}
