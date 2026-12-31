use glam::Vec2;

use crate::config::AppConfig;
use crate::types::MAX_MONITORS;

use super::layout::{
    SETTINGS_CONTENT_VIEWPORT, SettingsRect, blocked_app_unblock_rect, group_tiles_top,
    monitor_tile_rect, segment_option_rect, setting_row_rect, sidebar_category_rect,
    slider_hit_rect, slider_track_rect, theme_tile_rect,
};
use super::layout_groups::{category_reset_button_rect, visit_category_layout};
use super::schema::{
    ALL_SETTINGS_CATEGORIES, ControlKind, SettingGroupKind, SettingId, SettingsCategory,
};
use super::schema_kinds::{is_setting_disabled, setting_control_kind};
use super::{
    SETTINGS_CLOSE_HIT_RECT, SETTINGS_GRAB_HIT_RECT, SETTINGS_TEX_HEIGHT, SETTINGS_TEX_WIDTH,
    SettingsState,
};

/// Interactive target on the floating settings panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsHitTarget {
    Category(SettingsCategory),
    ThemeTile(usize),
    MonitorTile(usize),
    Toggle(SettingId),
    Segment(SettingId, u8),
    Slider(SettingId),
    UnblockApp(usize),
    ResetCategory(SettingsCategory),
    CloseButton,
    GrabBar,
}

const fn rect_contains(rect: (u32, u32, u32, u32), px: f32, py: f32) -> bool {
    let (x, y, w, h) = rect;
    px >= x as f32 && px <= (x + w) as f32 && py >= y as f32 && py <= (y + h) as f32
}

#[must_use]
pub fn is_settings_opaque_uv(uv: Vec2) -> bool {
    if !uv.x.is_finite()
        || !uv.y.is_finite()
        || !(0.0..=1.0).contains(&uv.x)
        || !(0.0..=1.0).contains(&uv.y)
    {
        return false;
    }
    let px = uv.x * SETTINGS_TEX_WIDTH as f32;
    let py = uv.y * SETTINGS_TEX_HEIGHT as f32;
    if py <= 660.0 {
        return true;
    }
    if py < 680.0 {
        return false;
    }
    rect_contains(SETTINGS_CLOSE_HIT_RECT, px, py) || rect_contains(SETTINGS_GRAB_HIT_RECT, px, py)
}

fn hit_settings_control(
    id: SettingId,
    row: SettingsRect,
    px: f32,
    py: f32,
    cfg: &AppConfig,
) -> Option<SettingsHitTarget> {
    if is_setting_disabled(id, cfg) {
        return None;
    }
    match setting_control_kind(id) {
        ControlKind::Switch => row
            .contains(px, py)
            .then_some(SettingsHitTarget::Toggle(id)),
        ControlKind::Slider { .. } => slider_hit_rect(row)
            .contains(px, py)
            .then_some(SettingsHitTarget::Slider(id)),
        ControlKind::Segment { count } => (0..count)
            .find(|&idx| segment_option_rect(row, count, idx).contains(px, py))
            .map(|idx| SettingsHitTarget::Segment(id, idx)),
    }
}

#[must_use]
pub fn hit_test_settings(
    uv: Vec2,
    state: &SettingsState,
    monitor_count: usize,
    cfg: &AppConfig,
) -> Option<SettingsHitTarget> {
    if !is_settings_opaque_uv(uv) {
        return None;
    }
    let px = uv.x * SETTINGS_TEX_WIDTH as f32;
    let py = uv.y * SETTINGS_TEX_HEIGHT as f32;
    if rect_contains(SETTINGS_CLOSE_HIT_RECT, px, py) {
        return Some(SettingsHitTarget::CloseButton);
    }
    if rect_contains(SETTINGS_GRAB_HIT_RECT, px, py) {
        return Some(SettingsHitTarget::GrabBar);
    }
    for cat in ALL_SETTINGS_CATEGORIES {
        if sidebar_category_rect(cat).contains(px, py) {
            return Some(SettingsHitTarget::Category(cat));
        }
    }
    if !SETTINGS_CONTENT_VIEWPORT.contains(px, py) {
        return None;
    }
    let mut found = None;
    visit_category_layout(
        state.active_category,
        state.theme_count,
        monitor_count,
        state.blocked_apps_count,
        cfg,
        state.scroll_offset,
        |_, group, rect| {
            if found.is_some() {
                return;
            }
            match group.kind {
                SettingGroupKind::Settings(ids) => {
                    for (idx, &id) in ids.iter().enumerate() {
                        let row = setting_row_rect(rect, idx);
                        found = hit_settings_control(id, row, px, py, cfg);
                        if found.is_some() {
                            break;
                        }
                    }
                }
                SettingGroupKind::ThemePicker => {
                    let top = group_tiles_top(rect);
                    for idx in 0..state.theme_count {
                        if theme_tile_rect(idx, top).contains(px, py) {
                            found = Some(SettingsHitTarget::ThemeTile(idx));
                            break;
                        }
                    }
                }
                SettingGroupKind::MonitorPicker => {
                    let top = group_tiles_top(rect);
                    let count = monitor_count.min(MAX_MONITORS);
                    for idx in 0..count {
                        if monitor_tile_rect(idx, monitor_count, top).contains(px, py) {
                            found = Some(SettingsHitTarget::MonitorTile(idx));
                            break;
                        }
                    }
                }
                SettingGroupKind::BlockedApps => {
                    for idx in 0..state.blocked_apps_count {
                        let row = setting_row_rect(rect, idx);
                        if blocked_app_unblock_rect(row).contains(px, py) {
                            found = Some(SettingsHitTarget::UnblockApp(idx));
                            break;
                        }
                    }
                }
            }
        },
    );
    if found.is_some() {
        return found;
    }
    let reset = category_reset_button_rect(
        state.active_category,
        state.theme_count,
        monitor_count,
        state.blocked_apps_count,
        cfg,
        state.scroll_offset,
    );
    reset
        .contains(px, py)
        .then_some(SettingsHitTarget::ResetCategory(state.active_category))
}

#[must_use]
pub fn slider_ratio_from_uv(uv: Vec2, row: SettingsRect) -> f32 {
    let track = slider_track_rect(row);
    if track.w <= 0.0 || !uv.x.is_finite() || !track.x.is_finite() {
        return 0.0;
    }
    let px = uv.x * SETTINGS_TEX_WIDTH as f32;
    ((px - track.x) / track.w).clamp(0.0, 1.0)
}
