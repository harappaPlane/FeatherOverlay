pub mod commands;
pub mod config;
pub mod desktop_bar;
pub mod keyboard_layout;
pub mod math;
pub mod monitor;
pub mod pointer_filter;
pub mod state;
pub mod types;
pub mod wrist;

pub use commands::{
    AppCommand, CommandBuffer, INITIAL_COMMAND_CAPACITY, emit_haptic, new_command_buffer,
};
pub use config::{
    AppConfig, ConfigError, DisplayConfig, InputConfig, KeyboardConfig, PerformanceConfig,
    WristConfig,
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
pub use types::{
    ControllerSample, DEFAULT_OVERLAY_DISTANCE, DesktopBarAction, DeviceBattery, DeviceRole,
    FrameInput, Hand, HapticKind, KeyVisualState, KeyboardLayoutKind, LASER_WIDTH_METERS,
    LaserVisual, MAX_MONITORS, MAX_RAY_LENGTH, MAX_TRACKED_DEVICES, MouseBtn, OverlayId,
    WristButtonAction,
};
pub use wrist::{
    LAUNCHER_BUTTONS, QUICK_SETTINGS_BUTTONS, WRIST_ASPECT_RATIO, WristButtonDef, WristState,
};
