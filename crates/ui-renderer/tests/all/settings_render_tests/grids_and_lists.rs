use crate::common::palette_with;

use super::support::{
    as_u32_rect, builtin_swatches, changed_in, changed_outside, group_rect, make_state, monitors,
    pixel, rect_has_visible, render_settings, swatch,
};
use domain::settings::{
    SettingsCategory, group_tiles_top, monitor_grid_metrics, monitor_tile_rect, theme_tile_rect,
};
use domain::{Language, Rgba8, SETTINGS_CONTENT_VIEWPORT, SETTINGS_CONTENT_X, ThemePalette};
use ui_renderer::{FontCache, SettingsRenderer};

fn composite_premul(base: [u8; 4], src: Rgba8) -> [u8; 4] {
    let sa = f32::from(src.a()) / 255.0;
    let inv = 1.0 - sa;
    let channel = |s: u8, b: u8| (f32::from(s) * sa + f32::from(b) * inv).round() as u8;
    [
        channel(src.r(), base[0]),
        channel(src.g(), base[1]),
        channel(src.b(), base[2]),
        (f32::from(src.a()) + f32::from(base[3]) * inv).round() as u8,
    ]
}

fn assert_margins_are_card_bg(
    frame: &[u8],
    card: (u32, u32, u32, u32),
    y_min: u32,
    y_max: u32,
    palette: &ThemePalette,
) {
    let (cx, cy, cw, ch) = card;
    let y0 = y_min.max(cy + 16);
    let y1 = y_max.min(cy + ch - 16);
    assert!(y0 < y1, "card margin y-range empty: {y0}..{y1}");
    let base_x = cx - 8;
    for y in y0..y1 {
        let expected = composite_premul(pixel(frame, base_x, y), palette.surface_muted);
        for x in (cx + 2..cx + 18).chain(cx + cw - 18..cx + cw - 2) {
            let got = pixel(frame, x, y);
            let matches = got.iter().zip(&expected).all(|(g, e)| g.abs_diff(*e) <= 2);
            assert!(
                matches,
                "margin pixel ({x},{y}) {got:?} != card bg {expected:?}"
            );
        }
    }
}

#[test]
fn monitor_grid_renders_two_three_col_and_six_four_by_two_tiles() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut frames = Vec::new();

    for count in [2usize, 6] {
        let mut renderer = SettingsRenderer::new();
        let monitor_list = monitors(count);
        let mut state = make_state(SettingsCategory::Display, Language::En, &monitor_list);
        let (frame, _) = render_settings!(
            &mut renderer,
            &mut state,
            &swatches,
            &blocked,
            &palette,
            &mut fonts
        );
        let expected = if count == 2 { (3, 1) } else { (4, 2) };
        assert_eq!(monitor_grid_metrics(count), expected, "count={count}");
        let card_rect = group_rect(
            &state,
            SettingsCategory::Display,
            1,
            swatches.len(),
            count,
            0,
        );
        let card = as_u32_rect(card_rect);
        let top = group_tiles_top(card_rect);
        let vp = as_u32_rect(SETTINGS_CONTENT_VIEWPORT);
        let mut min_y = u32::MAX;
        let mut max_y = 0u32;
        for idx in 0..count {
            let tile = as_u32_rect(monitor_tile_rect(idx, count, top));
            assert!(tile.0 >= SETTINGS_CONTENT_X as u32);
            assert!(tile.0 + tile.2 <= vp.0 + vp.2, "tile {idx} overflows");
            assert!(tile.1 + tile.3 <= vp.1 + vp.3, "tile {idx} clipped");
            assert!(
                tile.0 >= card.0 + 20,
                "monitor tile {idx}/{count} left padding: {tile:?} vs {card:?}"
            );
            assert!(
                tile.0 + tile.2 <= card.0 + card.2 - 20,
                "monitor tile {idx}/{count} right padding: {tile:?} vs {card:?}"
            );
            assert!(
                rect_has_visible(&frame, tile.0, tile.1, tile.0 + tile.2, tile.1 + tile.3),
                "monitor tile {idx}/{count} has no pixels"
            );
            min_y = min_y.min(tile.1);
            max_y = max_y.max(tile.1 + tile.3);
        }
        assert_margins_are_card_bg(&frame, card, min_y, max_y, &palette);
        frames.push(frame);
    }
    assert_ne!(frames[0], frames[1], "2 vs 6 monitors must differ");
}

#[test]
fn theme_picker_renders_custom_fifth_swatch_only_in_its_tile() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches4 = builtin_swatches!();
    let blocked: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Ui, Language::En, &monitors(1));
    let (four, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches4,
        &blocked,
        &palette,
        &mut fonts
    );

    let mut swatches5 = builtin_swatches!();
    swatches5.push(swatch!("custom", [255, 0, 255], [0, 255, 0]));
    let (five, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches5,
        &blocked,
        &palette,
        &mut fonts
    );
    let card_rect = group_rect(&state, SettingsCategory::Ui, 1, 5, 1, 0);
    let card = as_u32_rect(card_rect);
    let top = group_tiles_top(card_rect);
    let fifth = as_u32_rect(theme_tile_rect(4, top));
    let mut min_y = u32::MAX;
    let mut max_y = 0u32;
    for idx in 0..swatches5.len() {
        let tile = as_u32_rect(theme_tile_rect(idx, top));
        assert!(
            tile.0 >= card.0 + 20,
            "theme tile {idx} left padding: {tile:?} vs {card:?}"
        );
        assert!(
            tile.0 + tile.2 <= card.0 + card.2 - 20,
            "theme tile {idx} right padding: {tile:?} vs {card:?}"
        );
        min_y = min_y.min(tile.1);
        max_y = max_y.max(tile.1 + tile.3);
    }
    assert_margins_are_card_bg(&five, card, min_y, max_y, &palette);
    assert!(
        rect_has_visible(
            &five,
            fifth.0,
            fifth.1,
            fifth.0 + fifth.2,
            fifth.1 + fifth.3
        ),
        "custom fifth theme tile is empty"
    );
    assert!(
        changed_in(&four, &five, fifth) > 0,
        "fifth theme tile must change when added"
    );
    let margin_tile = (fifth.0 - 1, fifth.1 - 1, fifth.2 + 2, fifth.3 + 2);
    assert_eq!(
        changed_outside(&four, &five, margin_tile),
        0,
        "adding fifth theme must not disturb existing tiles"
    );
}
