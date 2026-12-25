pub mod battery_alert;
pub mod commands;
pub mod config;
pub mod desktop_bar;
pub mod keyboard_layout;
pub mod math;
pub mod monitor;
pub mod pointer_filter;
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
    AppCommand, CommandBuffer, INITIAL_COMMAND_CAPACITY, emit_haptic, new_command_buffer,
};
pub use config::{
    AppConfig, ConfigError, DisplayConfig, InputConfig, KeyboardConfig, Language,
    PerformanceConfig, ThemeName, UiConfig, WristConfig, default_theme_name,
};
pub use desktop_bar::{
    BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_POPOVER_CARD_PX, BAR_SETTINGS_BUTTON_PX,
    BAR_UPPER_HEIGHT_PX, BAR_UPPER_PLATE_PX, DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_TEX_HEIGHT,
    DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, DesktopBarState, OPACITY_SLIDER_HIT_PX,
    OPACITY_SLIDER_TRACK_PX, alpha_to_opacity_percent, bar_button_px_rect,
    desktop_bar_relative_pose, fps_chip_px_rect, hit_test_desktop_bar, is_desktop_bar_opaque_uv,
    monitor_chip_px_rect, opacity_percent_from_uv, opacity_percent_to_alpha, px_rect_to_uv,
    quantize_opacity_percent,
};
pub use keyboard_layout::{
    KEYBOARD_ASPECT_RATIO, KeyDef, KeyKind, KeyboardLayout, LayoutSpec, ModKey,
};
pub use math::RayHit;
pub use monitor::{MonitorLayout, MonitorRect};
pub use pointer_filter::PointerFilter;
pub use state::{AppState, DesktopWindowState, HAND_SWITCH_GRACE_MS, InteractionMode};
pub use theme::{
    BUILTIN_CHARCOAL, BUILTIN_MIDNIGHT, BUILTIN_PAPER, BUILTIN_STONE, DEFAULT_THEME_NAME, Rgba8,
    ThemePalette, ThemeSpec, builtin_theme_spec, resolve_palette,
};
pub use types::{
    ControllerSample, DEFAULT_OVERLAY_DISTANCE, DESKTOP_FPS_PRESETS, DesktopBarAction,
    DesktopBarPopover, DeviceBattery, DeviceRole, FrameInput, Hand, HapticKind, KeyVisualState,
    KeyboardLayoutKind, KeyboardSize, LASER_WIDTH_METERS, LaserVisual, MAX_DESKTOP_WINDOWS,
    MAX_MONITORS, MAX_OPACITY_PERCENT, MAX_RAY_LENGTH, MAX_TRACKED_DEVICES, MIN_OPACITY_PERCENT,
    MouseBtn, OPACITY_STEP_PERCENT, OverlayId, ToastKind, ToastMessage, WallClockKey, WindowId,
    WristButtonAction, WristHitTarget, WristToast, WristView,
};
pub use ui_tokens::{
    BORDER_WIDTH_PX, BUTTON_RADIUS_PX, DIRTY_RECT_MARGIN_PX, GLASS_EDGE_BOTTOM_PX,
    GLASS_EDGE_TOP_PX, KEY_GAP_PX, KEY_RADIUS_PX, MIN_HIT_TARGET_PT, PANEL_RADIUS_PX,
    REDUCE_TRANSPARENCY_MIN_ALPHA, WRIST_BATTERY_HIT_HEIGHT_PX, WRIST_BATTERY_HIT_WIDTH_PX,
    WRIST_CARD_RADIUS_PX,
};
pub use wrist::{
    BATTERY_DETAIL_AUTO_CLOSE_MS, BATTERY_DETAIL_BACK_RECT, BATTERY_DETAIL_BUTTONS,
    BATTERY_DETAIL_ROW_HEIGHT, BATTERY_DETAIL_ROW_STRIDE, BATTERY_DETAIL_ROW_Y_START, DOCK_BUTTONS,
    HOME_BUTTONS, QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT,
    QUICK_SETTINGS_ROW_STRIDE, QUICK_SETTINGS_ROW_Y_START, WRIST_ASPECT_RATIO,
    WRIST_CLOCK_DIRTY_RECT, WRIST_DOCK_PLATE_RECT, WRIST_EXPANDED_PLATE_RECT, WRIST_GAP_Y_RANGE,
    WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_HOME_BATTERY_HIT_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH,
    WRIST_TOAST_DURATION_MS, WRIST_TOAST_RECT, WRIST_UPPER_PLATE_RECT, WristButtonDef, WristState,
    apply_quick_setting, batteries_changed, battery_detail_row_rect, button_px_rect,
    hit_test_wrist, is_wrist_opaque_uv, normalize_battery, update_wrist_visibility,
    wrist_buttons_for_view, wrist_gaze_dot, wrist_relative_transform, wrist_world_transform,
};
