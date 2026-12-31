mod apply;
mod apply_slider;
mod clamp;
mod hit_test;
mod layout;
mod layout_groups;
mod reset;
mod schema;
mod schema_groups;
mod schema_kinds;

pub use apply::{
    SettingChangeFlags, apply_initial_monitor, apply_setting_segment, apply_setting_slider,
    apply_setting_toggle,
};
pub use clamp::{
    UI_TRIGGER_HYSTERESIS_GAP, UI_TRIGGER_PRESS_MAX, UI_TRIGGER_PRESS_MIN, UI_TRIGGER_RELEASE_MAX,
    UI_TRIGGER_RELEASE_MIN, set_grab_max_distance, set_grab_min_distance, set_trigger_press,
    set_trigger_release, set_wrist_hide_angle, set_wrist_show_angle,
};
pub use hit_test::{
    SettingsHitTarget, hit_test_settings, is_settings_opaque_uv, slider_ratio_from_uv,
};
pub use layout::{
    SETTINGS_CARD_INNER_WIDTH, SETTINGS_CARD_INNER_X, SETTINGS_CARD_PAD_X, SETTINGS_CARD_PAD_Y,
    SETTINGS_CARD_RADIUS, SETTINGS_CARD_TITLE_HEIGHT, SETTINGS_CONTENT_PAD_BOTTOM,
    SETTINGS_CONTENT_PAD_TOP, SETTINGS_CONTENT_PAD_X, SETTINGS_CONTENT_VIEWPORT,
    SETTINGS_CONTENT_WIDTH, SETTINGS_CONTENT_X, SETTINGS_FOOTER_HEIGHT, SETTINGS_GROUP_GAP,
    SETTINGS_MONITOR_TILE_HEIGHT, SETTINGS_RESET_BTN_HEIGHT, SETTINGS_RESET_BUTTON_WIDTH,
    SETTINGS_ROW_HEIGHT, SETTINGS_SEGMENT_GAP, SETTINGS_SEGMENT_WIDTH, SETTINGS_SLIDER_WIDTH,
    SETTINGS_THEME_TILE_HEIGHT, SETTINGS_TILE_GAP, SettingsRect, blocked_app_unblock_rect,
    group_tiles_top, monitor_grid_metrics, monitor_tile_rect, segment_group_rect,
    segment_option_rect, setting_row_rect, sidebar_category_rect, slider_hit_rect,
    slider_track_rect, switch_rect, theme_grid_metrics, theme_tile_rect,
};
pub use layout_groups::{
    category_content_height, category_reset_button_rect, group_card_height, group_footer_visible,
    max_scroll_offset, slider_row_rect_in_viewport, visit_category_layout,
};
pub use reset::reset_category;
pub use schema::{
    ALL_SETTINGS_CATEGORIES, ControlKind, SettingFooterKind, SettingGroupDef, SettingGroupKind,
    SettingId, SettingsCategory,
};
pub use schema_groups::category_groups;
pub use schema_kinds::{is_setting_disabled, setting_control_kind, setting_value_ratio};

use glam::Affine3A;

pub const SETTINGS_TEX_WIDTH: u32 = 1024;
pub const SETTINGS_TEX_HEIGHT: u32 = 728;
pub const SETTINGS_ASPECT_RATIO: f32 = 1024.0 / 728.0;
pub const SETTINGS_MAIN_RECT: (u32, u32, u32, u32) = (0, 0, 1024, 660);
pub const SETTINGS_MAIN_RADIUS_PX: f32 = 22.0;
pub const SETTINGS_SIDEBAR_WIDTH: u32 = 224;
pub const SETTINGS_HEADER_HEIGHT: u32 = 84;
pub const SETTINGS_GAP_Y_RANGE: (u32, u32) = (660, 680);
pub const SETTINGS_ORNAMENT_Y_RANGE: (u32, u32) = (680, 728);
pub const SETTINGS_CLOSE_VISUAL_RECT: (u32, u32, u32, u32) = (393, 685, 38, 38);
pub const SETTINGS_CLOSE_HIT_RECT: (u32, u32, u32, u32) = (388, 680, 48, 48);
pub const SETTINGS_GRAB_VISUAL_RECT: (u32, u32, u32, u32) = (445, 698, 148, 12);
pub const SETTINGS_GRAB_HIT_RECT: (u32, u32, u32, u32) = (436, 680, 176, 48);
pub const SETTINGS_SPAWN_DISTANCE_METERS: f32 = 1.2;
pub const SETTINGS_DEFAULT_WIDTH_METERS: f32 = 0.90;
pub const SETTINGS_MIN_WIDTH_METERS: f32 = 0.50;
pub const SETTINGS_MAX_WIDTH_METERS: f32 = 2.00;

/// Persistent state for the floating settings panel overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingsState {
    pub visible: bool,
    pub pending_show: bool,
    pub has_pose: bool,
    pub pose: Affine3A,
    pub width_meters: f32,
    pub active_category: SettingsCategory,
    pub scroll_offset: f32,
    pub hovered: Option<SettingsHitTarget>,
    pub pressed: Option<SettingsHitTarget>,
    pub active_slider: Option<SettingId>,
    pub slider_dirty: bool,
    pub theme_count: usize,
    pub blocked_apps_count: usize,
    pub dirty: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            visible: false,
            pending_show: false,
            has_pose: false,
            pose: Affine3A::IDENTITY,
            width_meters: SETTINGS_DEFAULT_WIDTH_METERS,
            active_category: SettingsCategory::Ui,
            scroll_offset: 0.0,
            hovered: None,
            pressed: None,
            active_slider: None,
            slider_dirty: false,
            theme_count: 4,
            blocked_apps_count: 0,
            dirty: true,
        }
    }
}
