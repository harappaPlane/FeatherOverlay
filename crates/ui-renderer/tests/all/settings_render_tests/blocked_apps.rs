use crate::common::palette_with;

use super::support::{
    as_u32_rect, builtin_swatches, changed_in, group_rect, make_state, monitors, rect_has_visible,
    render_settings,
};
use domain::Language;
use domain::settings::{SettingsCategory, blocked_app_unblock_rect, setting_row_rect};
use ui_renderer::{FontCache, SettingsRenderer};

#[test]
fn blocked_apps_empty_state_and_populated_unblock_rows() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = SettingsRenderer::new();
    let mut fonts = FontCache::new();
    let swatches = builtin_swatches!();
    let empty: Vec<String> = Vec::new();
    let mut state = make_state(SettingsCategory::Notifications, Language::En, &monitors(1));
    let (empty_frame, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &empty,
        &palette,
        &mut fonts
    );
    let empty_card = as_u32_rect(group_rect(
        &state,
        SettingsCategory::Notifications,
        1,
        swatches.len(),
        1,
        0,
    ));
    assert!(
        rect_has_visible(
            &empty_frame,
            empty_card.0,
            empty_card.1,
            empty_card.0 + empty_card.2,
            empty_card.1 + empty_card.3
        ),
        "empty blocked-apps state is blank"
    );

    let blocked = vec![
        "Discord".to_owned(),
        "Microsoft.Outlook".to_owned(),
        "Slack".to_owned(),
    ];
    let (populated, _) = render_settings!(
        &mut renderer,
        &mut state,
        &swatches,
        &blocked,
        &palette,
        &mut fonts
    );
    let card = group_rect(
        &state,
        SettingsCategory::Notifications,
        1,
        swatches.len(),
        1,
        blocked.len(),
    );
    let card_rect = as_u32_rect(card);
    assert!(
        changed_in(&empty_frame, &populated, card_rect) > 0,
        "populated rows must visibly replace empty state"
    );
    for idx in 0..blocked.len() {
        let row = as_u32_rect(setting_row_rect(card, idx));
        let unblock = as_u32_rect(blocked_app_unblock_rect(setting_row_rect(card, idx)));
        assert!(rect_has_visible(
            &populated,
            row.0,
            row.1,
            row.0 + row.2,
            row.1 + row.3
        ));
        assert!(
            rect_has_visible(
                &populated,
                unblock.0,
                unblock.1,
                unblock.0 + unblock.2,
                unblock.1 + unblock.3
            ),
            "row {idx} unblock button has no pixels"
        );
    }
}
