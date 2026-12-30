use crate::config::AppConfig;

use super::layout::{
    SETTINGS_CARD_PAD_Y, SETTINGS_CARD_TITLE_HEIGHT, SETTINGS_CONTENT_PAD_BOTTOM,
    SETTINGS_CONTENT_PAD_TOP, SETTINGS_CONTENT_VIEWPORT, SETTINGS_CONTENT_WIDTH,
    SETTINGS_CONTENT_X, SETTINGS_FOOTER_HEIGHT, SETTINGS_GROUP_GAP, SETTINGS_MONITOR_TILE_HEIGHT,
    SETTINGS_RESET_BTN_HEIGHT, SETTINGS_RESET_BUTTON_WIDTH, SETTINGS_ROW_HEIGHT,
    SETTINGS_THEME_TILE_HEIGHT, SETTINGS_TILE_GAP, SettingsRect, monitor_grid_metrics,
    setting_row_rect, theme_grid_metrics,
};
use super::schema::{
    ALL_SETTINGS_CATEGORIES, SettingFooterKind, SettingGroupDef, SettingGroupKind, SettingId,
    SettingsCategory,
};
use super::schema_groups::category_groups;

#[must_use]
pub fn group_card_height(
    group: &SettingGroupDef,
    theme_count: usize,
    monitor_count: usize,
    blocked_apps_count: usize,
) -> f32 {
    let body = match group.kind {
        SettingGroupKind::Settings(ids) => ids.len() as f32 * SETTINGS_ROW_HEIGHT,
        SettingGroupKind::ThemePicker => {
            let (_, rows) = theme_grid_metrics(theme_count);
            rows as f32 * SETTINGS_THEME_TILE_HEIGHT + (rows.max(1) - 1) as f32 * SETTINGS_TILE_GAP
        }
        SettingGroupKind::MonitorPicker => {
            let (_, rows) = monitor_grid_metrics(monitor_count);
            rows as f32 * SETTINGS_MONITOR_TILE_HEIGHT
                + (rows.max(1) - 1) as f32 * SETTINGS_TILE_GAP
        }
        SettingGroupKind::BlockedApps => blocked_apps_count.max(1) as f32 * SETTINGS_ROW_HEIGHT,
    };
    let body = if body.is_finite() { body } else { 0.0 };
    SETTINGS_CARD_PAD_Y * 2.0 + SETTINGS_CARD_TITLE_HEIGHT + body
}

#[must_use]
pub fn group_footer_visible(footer: Option<SettingFooterKind>, cfg: &AppConfig) -> bool {
    match footer {
        Some(SettingFooterKind::ReduceTransparencyNote) => cfg.ui.reduce_transparency,
        Some(SettingFooterKind::WristDisabledWarning) => !cfg.wrist.enabled,
        None => false,
    }
}

fn stack_height(
    cat: SettingsCategory,
    theme_count: usize,
    monitor_count: usize,
    blocked_apps_count: usize,
    cfg: &AppConfig,
) -> f32 {
    let mut height = SETTINGS_CONTENT_PAD_TOP;
    for group in category_groups(cat) {
        height += group_card_height(group, theme_count, monitor_count, blocked_apps_count);
        if group_footer_visible(group.footer, cfg) {
            height += SETTINGS_FOOTER_HEIGHT;
        }
        height += SETTINGS_GROUP_GAP;
    }
    height
}

pub fn visit_category_layout(
    cat: SettingsCategory,
    theme_count: usize,
    monitor_count: usize,
    blocked_apps_count: usize,
    cfg: &AppConfig,
    scroll_offset: f32,
    mut visit: impl FnMut(usize, &'static SettingGroupDef, SettingsRect),
) {
    let scroll = if scroll_offset.is_finite() {
        scroll_offset
    } else {
        0.0
    };
    let mut y = SETTINGS_CONTENT_VIEWPORT.y + SETTINGS_CONTENT_PAD_TOP - scroll;
    for (idx, group) in category_groups(cat).iter().enumerate() {
        let h = group_card_height(group, theme_count, monitor_count, blocked_apps_count);
        let rect = SettingsRect {
            x: SETTINGS_CONTENT_X,
            y,
            w: SETTINGS_CONTENT_WIDTH,
            h,
        };
        visit(idx, group, rect);
        y += h;
        if group_footer_visible(group.footer, cfg) {
            y += SETTINGS_FOOTER_HEIGHT;
        }
        y += SETTINGS_GROUP_GAP;
    }
}

#[must_use]
pub fn category_content_height(
    cat: SettingsCategory,
    theme_count: usize,
    monitor_count: usize,
    blocked_apps_count: usize,
    cfg: &AppConfig,
) -> f32 {
    let height = stack_height(cat, theme_count, monitor_count, blocked_apps_count, cfg)
        + SETTINGS_RESET_BTN_HEIGHT
        + SETTINGS_CONTENT_PAD_BOTTOM;
    if height.is_finite() { height } else { 0.0 }
}

#[must_use]
pub fn max_scroll_offset(
    cat: SettingsCategory,
    theme_count: usize,
    monitor_count: usize,
    blocked_apps_count: usize,
    cfg: &AppConfig,
) -> f32 {
    let content = category_content_height(cat, theme_count, monitor_count, blocked_apps_count, cfg);
    (content - SETTINGS_CONTENT_VIEWPORT.h).max(0.0)
}

#[must_use]
pub fn category_reset_button_rect(
    cat: SettingsCategory,
    theme_count: usize,
    monitor_count: usize,
    blocked_apps_count: usize,
    cfg: &AppConfig,
    scroll_offset: f32,
) -> SettingsRect {
    let scroll = if scroll_offset.is_finite() {
        scroll_offset
    } else {
        0.0
    };
    let stack = stack_height(cat, theme_count, monitor_count, blocked_apps_count, cfg);
    SettingsRect {
        x: SETTINGS_CONTENT_X,
        y: SETTINGS_CONTENT_VIEWPORT.y + stack - scroll,
        w: SETTINGS_RESET_BUTTON_WIDTH,
        h: SETTINGS_RESET_BTN_HEIGHT,
    }
}

fn find_setting_row(
    id: SettingId,
    state: &super::SettingsState,
    monitor_count: usize,
    cfg: &AppConfig,
) -> Option<SettingsRect> {
    let mut found = None;
    for cat in ALL_SETTINGS_CATEGORIES {
        visit_category_layout(
            cat,
            state.theme_count,
            monitor_count,
            state.blocked_apps_count,
            cfg,
            state.scroll_offset,
            |_, group, rect| {
                if found.is_some() {
                    return;
                }
                if let SettingGroupKind::Settings(ids) = group.kind
                    && let Some(idx) = ids.iter().position(|&item| item == id)
                {
                    let row = setting_row_rect(rect, idx);
                    let vp = SETTINGS_CONTENT_VIEWPORT;
                    if row.y + row.h > vp.y && row.y < vp.y + vp.h {
                        found = Some(row);
                    }
                }
            },
        );
        if found.is_some() {
            break;
        }
    }
    found
}

#[must_use]
pub fn slider_row_rect_in_viewport(
    id: SettingId,
    state: &super::SettingsState,
    monitor_count: usize,
    cfg: &AppConfig,
) -> Option<SettingsRect> {
    find_setting_row(id, state, monitor_count, cfg)
}
