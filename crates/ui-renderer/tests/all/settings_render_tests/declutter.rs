use crate::common::palette_with;

use super::support::{
    as_u32_rect, builtin_swatches, changed_in, group_rect, make_state, monitors, pixel,
    render_settings,
};
use domain::settings::{
    SettingsCategory, group_tiles_top, sidebar_category_rect, theme_tile_rect,
    visit_category_layout,
};
use domain::{Language, Rgba8, SETTINGS_CONTENT_X, ThemeName};
use ui_renderer::{FontCache, SettingsRenderer};

struct Harness {
    renderer: SettingsRenderer,
    fonts: FontCache,
    swatches: Vec<ui_renderer::ThemeSwatch<'static>>,
    blocked: Vec<String>,
}

impl Harness {
    fn new() -> Self {
        Self {
            renderer: SettingsRenderer::new(),
            fonts: FontCache::new(),
            swatches: builtin_swatches!(),
            blocked: Vec::new(),
        }
    }

    fn render(&mut self, state: &mut domain::AppState, palette: &domain::ThemePalette) -> Vec<u8> {
        let out = render_settings!(
            &mut self.renderer,
            state,
            &self.swatches,
            &self.blocked,
            palette,
            &mut self.fonts
        );
        out.0
    }
}

fn opaque_accent_in(frame: &[u8], region: (u32, u32, u32, u32), accent: Rgba8) -> bool {
    let (x0, y0, x1, y1) = region;
    (y0..y1).any(|y| {
        (x0..x1).any(|x| {
            let p = pixel(frame, x, y);
            p[3] >= 250
                && p[0].abs_diff(accent.r()) <= 8
                && p[1].abs_diff(accent.g()) <= 8
                && p[2].abs_diff(accent.b()) <= 8
        })
    })
}

#[test]
fn sidebar_and_theme_tiles_drop_active_dots_but_keep_selection_styling() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut h = Harness::new();
    let mut state = make_state(SettingsCategory::Ui, Language::En, &monitors(1));
    let before = h.render(&mut state, &palette);

    let row = as_u32_rect(sidebar_category_rect(SettingsCategory::Ui));
    let cy = row.1 + row.3 / 2;
    let dot = (row.0 + row.2 - 24, cy - 8, row.0 + row.2 - 8, cy + 8);
    assert!(
        !opaque_accent_in(&before, dot, palette.accent),
        "active sidebar row must not draw a right-end accent dot"
    );
    let card = group_rect(&state, SettingsCategory::Ui, 1, h.swatches.len(), 1, 0);
    let top = group_tiles_top(card);
    for idx in 0..h.swatches.len() {
        let tile = as_u32_rect(theme_tile_rect(idx, top));
        let tcy = tile.1 + tile.3 / 2;
        let dot = (tile.0 + tile.2 - 28, tcy - 9, tile.0 + tile.2 - 8, tcy + 9);
        assert!(
            !opaque_accent_in(&before, dot, palette.accent),
            "theme tile {idx} must not draw a right-end accent dot"
        );
    }

    state.config.ui.theme = ThemeName::from("paper").unwrap_or_default();
    let themed = h.render(&mut state, &palette);
    let ui_tile = as_u32_rect(theme_tile_rect(0, top));
    let paper_tile = as_u32_rect(theme_tile_rect(1, top));
    assert!(
        changed_in(&before, &themed, ui_tile) > 0 && changed_in(&before, &themed, paper_tile) > 0,
        "active theme tile highlight must move without a dot"
    );
    state.settings.active_category = SettingsCategory::Keyboard;
    let after = h.render(&mut state, &palette);
    let kb_row = as_u32_rect(sidebar_category_rect(SettingsCategory::Keyboard));
    assert!(
        changed_in(&before, &after, row) > 0 && changed_in(&before, &after, kb_row) > 0,
        "sidebar selection highlight must move with the active category"
    );
}

#[test]
fn category_header_has_no_subtitle_under_title() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut h = Harness::new();
    let (x0, x1) = (SETTINGS_CONTENT_X as u32, 900u32);
    for category in [SettingsCategory::Ui, SettingsCategory::Keyboard] {
        let mut state = make_state(category, Language::En, &monitors(1));
        let frame = h.render(&mut state, &palette);
        for y in 56..70 {
            let reference = pixel(&frame, x1, y);
            for x in x0..x1 {
                assert_eq!(
                    pixel(&frame, x, y),
                    reference,
                    "category {category:?} still has subtitle ink at ({x},{y})"
                );
            }
        }
    }
}

fn card_perimeter_has_magenta(frame: &[u8], card: (u32, u32, u32, u32)) -> bool {
    let (cx, cy, cw, ch) = card;
    let magenta = |x: u32, y: u32| {
        let p = pixel(frame, x, y);
        i32::from(p[0]) - i32::from(p[1]) > 40 && i32::from(p[2]) - i32::from(p[1]) > 40
    };
    let xs = cx + 20..cx + cw - 20;
    let mut ys = cy + 20..cy + ch - 20;
    xs.clone().any(|x| {
        (cy.saturating_sub(1)..=cy + 1).any(|y| magenta(x, y))
            || (cy + ch - 1..=cy + ch + 1).any(|y| magenta(x, y))
    }) || ys.any(|y| {
        (cx.saturating_sub(1)..=cx + 1).any(|x| magenta(x, y))
            || (cx + cw - 1..=cx + cw + 1).any(|x| magenta(x, y))
    })
}

#[test]
fn settings_cards_are_borderless() {
    let mut palette = palette_with("charcoal", false, 1.0);
    palette.border = Rgba8::new(255, 0, 255, 255);
    let mut h = Harness::new();
    let mut state = make_state(SettingsCategory::Ui, Language::En, &monitors(1));
    let frame = h.render(&mut state, &palette);

    let mut cards = Vec::new();
    visit_category_layout(
        SettingsCategory::Ui,
        h.swatches.len(),
        1,
        0,
        &state.config,
        state.settings.scroll_offset,
        |_, _, rect| cards.push(as_u32_rect(rect)),
    );
    assert!(cards.len() >= 2, "expected at least two Ui cards");
    for (idx, card) in cards.into_iter().enumerate() {
        assert!(
            !card_perimeter_has_magenta(&frame, card),
            "card {idx} still draws a border stroke"
        );
    }
}

#[test]
fn sidebar_header_renders_featheroverlay_logo_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut h = Harness::new();
    let mut state = make_state(SettingsCategory::Ui, Language::En, &monitors(1));
    let frame = h.render(&mut state, &palette);
    let (lx, ly, lw, lh) = (20u32, 24u32, 28u32, 28u32);
    let ink = (ly..ly + lh)
        .flat_map(|y| (lx..lx + lw).map(move |x| (x, y)))
        .filter(|&(x, y)| pixel(&frame, x, y)[3] >= 200)
        .count();
    assert!(
        ink >= 8,
        "logo rect (20,24,28,28) has no opaque glyph ink (got {ink})"
    );
}
