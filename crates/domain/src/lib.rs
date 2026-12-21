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

pub use commands::{
    AppCommand, CommandBuffer, INITIAL_COMMAND_CAPACITY, emit_haptic, new_command_buffer,
};
pub use config::{
    AppConfig, ConfigError, DisplayConfig, InputConfig, KeyboardConfig, PerformanceConfig,
    ThemeName, UiConfig, WristConfig, default_theme_name,
};
pub use desktop_bar::{
    DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_WIDTH_METERS, DesktopBarState, LOCK_BUTTON_RECT,
    MONITOR_BUTTON_RECT, PICKER_ROW_HEIGHT, PICKER_ROW_STRIDE, PICKER_U_MAX, PICKER_U_MIN,
    PICKER_V_START, desktop_bar_relative_pose, hit_test_desktop_bar, picker_row_rect,
};
pub use keyboard_layout::{KEYBOARD_ASPECT_RATIO, KeyDef, KeyKind, KeyboardLayout, ModKey};
pub use math::RayHit;
pub use monitor::{MonitorLayout, MonitorRect};
pub use pointer_filter::PointerFilter;
pub use state::{AppState, HAND_SWITCH_GRACE_MS, InteractionMode};
pub use theme::{
    BUILTIN_CHARCOAL, BUILTIN_MIDNIGHT, BUILTIN_PAPER, BUILTIN_STONE, DEFAULT_THEME_NAME, Rgba8,
    ThemePalette, ThemeSpec, builtin_theme_spec, resolve_palette,
};
pub use types::{
    ControllerSample, DEFAULT_OVERLAY_DISTANCE, DesktopBarAction, DeviceBattery, DeviceRole,
    FrameInput, Hand, HapticKind, KeyVisualState, KeyboardLayoutKind, KeyboardSize,
    LASER_WIDTH_METERS, LaserVisual, MAX_MONITORS, MAX_RAY_LENGTH, MAX_TRACKED_DEVICES, MouseBtn,
    OverlayId, WristButtonAction,
};
pub use ui_tokens::{
    BORDER_WIDTH_PX, BUTTON_RADIUS_PX, DIRTY_RECT_MARGIN_PX, GLASS_EDGE_BOTTOM_PX,
    GLASS_EDGE_TOP_PX, KEY_GAP_PX, KEY_RADIUS_PX, MIN_HIT_TARGET_PT, PANEL_RADIUS_PX,
    REDUCE_TRANSPARENCY_MIN_ALPHA, WRIST_BATTERY_HIT_HEIGHT_PX, WRIST_BATTERY_HIT_WIDTH_PX,
    WRIST_CARD_RADIUS_PX,
};
pub use wrist::{
    LAUNCHER_BUTTONS, QUICK_SETTINGS_BUTTONS, WRIST_ASPECT_RATIO, WristButtonDef, WristState,
};
