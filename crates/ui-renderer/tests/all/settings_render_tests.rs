use crate::common;

use common::{drawn, palette_with, premul_ok};
use domain::settings::SettingsCategory;
use domain::{Language, SETTINGS_CLOSE_VISUAL_RECT, SETTINGS_GRAB_VISUAL_RECT};
use ui_renderer::{DirtyRect, FontCache, SettingsRenderer};

mod blocked_apps;
mod category_pages;
mod declutter;
mod grids_and_lists;
mod scroll_clipping;
mod state_variants;
mod support;

use support::{
    HEIGHT, WIDTH, as_u32_rect, builtin_swatches, make_state, monitors, pixel, rect_has_visible,
    rect_is_transparent, render_settings,
};

fn palette() -> domain::ThemePalette {
    palette_with("charcoal", false, 1.0)
}

#[test]
fn settings_dimensions_and_premultiplied_pixels_across_themes() {
    let mut renderer = SettingsRenderer::new();
    assert_eq!(renderer.dimensions(), (1024, 728));
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    for theme in ["charcoal", "paper", "stone", "midnight"] {
        let palette = palette_with(theme, false, 1.0);
        let mut state = make_state(SettingsCategory::Ui, Language::Ja, &monitors(1));
        let (frame, dirty) = render_settings!(
            &mut renderer,
            &mut state,
            &swatches,
            &blocked,
            &palette,
            &mut fonts
        );
        assert_eq!(frame.len(), (WIDTH * HEIGHT * 4) as usize);
        assert_eq!(dirty, DirtyRect::full(1024, 728), "{theme}");
        assert!(drawn(&frame), "{theme}: frame is empty");
        assert!(premul_ok(&frame), "{theme}: non-premultiplied pixel");
        assert!(rect_has_visible(&frame, 0, 0, WIDTH, 660), "{theme}");
    }
}

#[test]
fn gap_row_is_fully_transparent_and_ornament_has_visible_close_and_grab() {
    let palette = palette();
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
    assert!(
        rect_is_transparent(&frame, 0, 660, WIDTH, 680),
        "gap y=660..680 must be 100% transparent"
    );

    let (cx, cy, cw, ch) = SETTINGS_CLOSE_VISUAL_RECT;
    let (gx, gy, gw, gh) = SETTINGS_GRAB_VISUAL_RECT;
    assert!(rect_has_visible(&frame, cx, cy, cx + cw, cy + ch));
    assert!(rect_has_visible(&frame, gx, gy, gx + gw, gy + gh));
    for y in 680..HEIGHT {
        for x in 0..WIDTH {
            let in_close = x >= cx && x < cx + cw && y >= cy && y < cy + ch;
            let in_grab = x >= gx && x < gx + gw && y >= gy && y < gy + gh;
            if !in_close && !in_grab {
                assert_eq!(
                    pixel(&frame, x, y),
                    [0, 0, 0, 0],
                    "ornament pixel ({x},{y}) outside close/grab must be transparent"
                );
            }
        }
    }
}

#[test]
fn repeated_identical_render_returns_empty_dirty_rect() {
    let palette = palette();
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked = vec!["Discord".to_owned()];
    let mut state = make_state(SettingsCategory::Notifications, Language::En, &monitors(2));
    let (first, dirty) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert_eq!(dirty, DirtyRect::full(1024, 728));
    assert_eq!(renderer.render_count(), 1);

    let (second, dirty) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert!(dirty.is_empty(), "identical render must report empty dirty");
    assert_eq!(second, first);
    assert_eq!(renderer.render_count(), 1);

    state.settings.active_category = SettingsCategory::Ui;
    let (_, dirty) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    assert!(!dirty.is_empty(), "state change must redraw");
    assert_eq!(renderer.render_count(), 2);
}

#[test]
fn main_window_rounded_corners_are_transparent() {
    let palette = palette();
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
    for (x, y) in [(0, 0), (WIDTH - 1, 0), (0, 659), (WIDTH - 1, 659)] {
        assert_eq!(pixel(&frame, x, y), [0, 0, 0, 0], "corner ({x},{y})");
    }
    let content = domain::SETTINGS_CONTENT_VIEWPORT;
    let (rx, ry, rw, rh) = as_u32_rect(content);
    assert!(rect_has_visible(&frame, rx, ry, rx + rw, ry + rh));
}
