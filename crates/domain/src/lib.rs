pub mod battery_alert;
pub mod commands;
pub mod config;
pub mod desktop_bar;
pub mod keyboard_layout;
pub mod math;
pub mod monitor;
pub mod pointer_filter;
pub mod settings;
pub mod state;
pub mod theme;
pub mod types;
pub mod ui_tokens;
pub mod wrist;

pub use battery_alert::{
    BatteryAlertTracker, LOW_BATTERY_CLEAR_THRESHOLD, LOW_BATTERY_TRIGGER_THRESHOLD,
    device_role_for_slot,
};
pub use commands::{
    AppCommand, CommandBuffer, INITIAL_COMMAND_CAPACITY, emit_haptic, emit_keyboard_haptic,
    emit_notification_haptic, new_command_buffer,
};
pub use config::{
    AppConfig, ConfigError, DisplayConfig, InputConfig, KeyboardConfig, Language,
    NotificationConfig, PerformanceConfig, ThemeName, UiConfig, WristConfig, default_theme_name,
};
pub use desktop_bar::{
    BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_POPOVER_CARD_PX, BAR_SETTINGS_BUTTON_PX,
    BAR_UPPER_HEIGHT_PX, BAR_UPPER_PLATE_PX, BAR4_DELETE_BUTTON_PX, BAR4_LOCK_BUTTON_PX,
    BAR4_MONITOR_BUTTON_PX, BAR4_SETTINGS_BUTTON_PX, BAR4_UPPER_PLATE_PX, DESKTOP_BAR_ASPECT_RATIO,
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, DesktopBarState,
    OPACITY_SLIDER_HIT_PX, OPACITY_SLIDER_TRACK_PX, RADIAL_ANGLE_HYSTERESIS_RAD, RADIAL_CENTER_PX,
    RADIAL_DEADZONE_DEFAULT_PX, RADIAL_DEADZONE_HYSTERESIS_PX, RADIAL_DIRTY_RECT_PX,
    RADIAL_OUTER_RADIUS_PX, RADIAL_SHORT_PRESS_MARGIN_PX, RADIAL_Z_OFFSET_M,
    alpha_to_opacity_percent, bar_button_px_rect, bar_button_px_rect_for,
    desktop_bar_relative_pose, fps_chip_px_rect, hit_test_desktop_bar, is_desktop_bar_opaque_uv,
    opacity_percent_from_uv, opacity_percent_to_alpha, px_rect_to_uv, quantize_opacity_percent,
    radial_overlay_pose, radial_sector_angles, radial_select_sector, upper_plate_px_rect,
};
pub use keyboard_layout::{
    KEYBOARD_ASPECT_RATIO, KEYBOARD_HEADER_HEIGHT_PX, KeyDef, KeyKind, KeyboardLayout, LayoutSpec,
    LockKey, ModKey,
};
pub use math::RayHit;
pub use monitor::{MonitorLayout, MonitorRect};
pub use pointer_filter::PointerFilter;
pub use settings::{
    ALL_SETTINGS_CATEGORIES, ControlKind, SETTINGS_ASPECT_RATIO, SETTINGS_CARD_INNER_WIDTH,
    SETTINGS_CARD_INNER_X, SETTINGS_CARD_PAD_X, SETTINGS_CARD_PAD_Y, SETTINGS_CARD_RADIUS,
    SETTINGS_CARD_TITLE_HEIGHT, SETTINGS_CLOSE_HIT_RECT, SETTINGS_CLOSE_VISUAL_RECT,
    SETTINGS_CONTENT_PAD_BOTTOM, SETTINGS_CONTENT_PAD_TOP, SETTINGS_CONTENT_PAD_X,
    SETTINGS_CONTENT_VIEWPORT, SETTINGS_CONTENT_WIDTH, SETTINGS_CONTENT_X,
    SETTINGS_DEFAULT_WIDTH_METERS, SETTINGS_FOOTER_HEIGHT, SETTINGS_GAP_Y_RANGE,
    SETTINGS_GRAB_HIT_RECT, SETTINGS_GRAB_VISUAL_RECT, SETTINGS_GROUP_GAP, SETTINGS_HEADER_HEIGHT,
    SETTINGS_MAIN_RADIUS_PX, SETTINGS_MAIN_RECT, SETTINGS_MAX_WIDTH_METERS,
    SETTINGS_MIN_WIDTH_METERS, SETTINGS_MONITOR_TILE_HEIGHT, SETTINGS_ORNAMENT_Y_RANGE,
    SETTINGS_RESET_BTN_HEIGHT, SETTINGS_RESET_BUTTON_WIDTH, SETTINGS_ROW_HEIGHT,
    SETTINGS_SEGMENT_GAP, SETTINGS_SEGMENT_WIDTH, SETTINGS_SIDEBAR_WIDTH, SETTINGS_SLIDER_WIDTH,
    SETTINGS_SPAWN_DISTANCE_METERS, SETTINGS_TEX_HEIGHT, SETTINGS_TEX_WIDTH,
    SETTINGS_THEME_TILE_HEIGHT, SETTINGS_TILE_GAP, SettingChangeFlags, SettingFooterKind,
    SettingGroupDef, SettingGroupKind, SettingId, SettingsCategory, SettingsHitTarget,
    SettingsRect, SettingsState, UI_TRIGGER_HYSTERESIS_GAP, UI_TRIGGER_PRESS_MAX,
    UI_TRIGGER_PRESS_MIN, UI_TRIGGER_RELEASE_MAX, UI_TRIGGER_RELEASE_MIN, apply_initial_monitor,
    apply_setting_segment, apply_setting_slider, apply_setting_toggle, blocked_app_unblock_rect,
    category_content_height, category_groups, category_reset_button_rect, group_card_height,
    group_footer_visible, group_tiles_top, hit_test_settings, is_setting_disabled,
    is_settings_opaque_uv, max_scroll_offset, monitor_grid_metrics, monitor_tile_rect,
    reset_category, segment_group_rect, segment_option_rect, set_grab_max_distance,
    set_grab_min_distance, set_trigger_press, set_trigger_release, set_wrist_hide_angle,
    set_wrist_show_angle, setting_control_kind, setting_row_rect, setting_value_ratio,
    sidebar_category_rect, slider_hit_rect, slider_ratio_from_uv, slider_row_rect_in_viewport,
    slider_track_rect, switch_rect, theme_grid_metrics, theme_tile_rect, visit_category_layout,
};
pub use state::{AppState, DesktopWindowState, GrabScaleState, InteractionMode};
pub use theme::{
    BUILTIN_CHARCOAL, BUILTIN_MIDNIGHT, BUILTIN_PAPER, BUILTIN_STONE, DEFAULT_THEME_NAME, Rgba8,
    ThemePalette, ThemeSpec, builtin_theme_spec, resolve_palette,
};
pub use types::{
    ControllerSample, DEFAULT_OVERLAY_DISTANCE, DESKTOP_FPS_PRESETS, DesktopBarAction,
    DesktopBarPopover, DeviceBattery, DeviceRole, FrameInput, Hand, HapticKind, KeyVisualState,
    KeyboardLayoutKind, KeyboardLockStates, KeyboardSize, LASER_WIDTH_METERS, LaserVisual,
    MAX_DESKTOP_WINDOWS, MAX_MONITORS, MAX_OPACITY_PERCENT, MAX_RAY_LENGTH, MAX_TRACKED_DEVICES,
    MAX_WRIST_TOASTS, MIN_OPACITY_PERCENT, MediaControlCmd, MediaTickState, MouseBtn,
    OPACITY_STEP_PERCENT, OverlayId, ToastKind, ToastMessage, WRIST_BATTERY_VISIBLE_ROWS,
    WRIST_TOAST_VISIBLE_SLOTS, WallClockKey, WindowId, WristButtonAction, WristHitTarget,
    WristMediaHit, WristToast, WristToastHit,
};
pub use ui_tokens::{
    BORDER_WIDTH_PX, BUTTON_RADIUS_PX, DIRTY_RECT_MARGIN_PX, GLASS_EDGE_BOTTOM_PX,
    GLASS_EDGE_TOP_PX, KEY_GAP_PX, KEY_RADIUS_PX, MIN_HIT_TARGET_PT, PANEL_RADIUS_PX,
    REDUCE_TRANSPARENCY_MIN_ALPHA, WRIST_BATTERY_HIT_HEIGHT_PX, WRIST_BATTERY_HIT_WIDTH_PX,
    WRIST_CARD_RADIUS_PX,
};
pub use wrist::{
    BATTERY_SLIDE_X_M, DOCK_BUTTONS, HOME_BUTTONS, MEDIA_SLIDE_Y_M, SATELLITE_ANIM_DURATION_SECS,
    SATELLITE_GAP_PX, SatelliteAnim, SatelliteAnimStep, TOAST_SLIDE_X_M, WRIST_ASPECT_RATIO,
    WRIST_BATTERY_TEX_HEIGHT, WRIST_BATTERY_TEX_WIDTH, WRIST_CLOCK_DIRTY_RECT,
    WRIST_DOCK_PLATE_RECT, WRIST_DRAG_SCROLL_DEADZONE_PX, WRIST_DRAG_SCROLL_STEP_PX,
    WRIST_GAP_Y_RANGE, WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_HOME_BATTERY_HIT_RECT,
    WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT, WRIST_MEDIA_TEX_WIDTH, WRIST_TEX_HEIGHT,
    WRIST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH, WRIST_UPPER_PLATE_RECT,
    WristButtonDef, WristScrollDrag, WristState, WristToastEntry, WristToastList,
    batteries_changed, button_px_rect, hit_test_wrist, hit_test_wrist_media, hit_test_wrist_toast,
    is_wrist_opaque_uv, is_wrist_toast_opaque_uv, normalize_battery, satellite_dimensions_px,
    satellite_local_offset, satellite_relative_transform, satellite_width_meters,
    satellite_world_transform, update_wrist_visibility, wrist_gaze_dot, wrist_relative_transform,
    wrist_world_transform,
};
