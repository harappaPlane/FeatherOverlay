mod notification;
mod ui;
mod validate;

use core::fmt;
use serde::{Deserialize, Serialize};

pub use self::notification::NotificationConfig;
pub use self::ui::{Language, ThemeName, UiConfig, default_theme_name};
use crate::types::{Hand, KeyboardLayoutKind, KeyboardSize};

/// Validation failure for [`AppConfig`] and its sub-configurations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    OutOfRange { field: &'static str },
    InvalidInvariant { message: &'static str },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange { field } => write!(f, "config field `{field}` is out of range"),
            Self::InvalidInvariant { message } => write!(f, "invalid config invariant: {message}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Desktop overlay display configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    pub initial_monitor: usize,
    pub diagonal_meters: f32,
    pub opacity: f32,
    pub show_laser_beam: bool,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            initial_monitor: 0,
            diagonal_meters: 1.38,
            opacity: 1.0,
            show_laser_beam: false,
        }
    }
}

/// Frame pacing and capture throttling configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    pub input_fps: u32,
    pub capture_fps: u32,
    pub idle_fps: u32,
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            input_fps: 90,
            capture_fps: 30,
            idle_fps: 15,
        }
    }
}

/// Laser pointer, trigger hysteresis, double-click snap, and grab configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputConfig {
    pub trigger_press_threshold: f32,
    pub trigger_release_threshold: f32,
    pub double_click_window_ms: u64,
    pub double_click_snap_radius_px: u32,
    pub scroll_sensitivity: f32,
    pub stick_deadzone: f32,
    pub grab_depth_speed: f32,
    pub grab_scale_speed: f32,
    pub grab_min_distance: f32,
    pub grab_max_distance: f32,
    pub grab_smoothing: f32,
    pub pointer_smoothing: f32,
    pub haptics_enabled: bool,
    pub haptics_intensity: f32,
    pub block_vr_input: bool,
    pub radial_hold_ms: u64,
    pub radial_deadzone_px: u32,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            trigger_press_threshold: 0.80,
            trigger_release_threshold: 0.60,
            double_click_window_ms: 300,
            double_click_snap_radius_px: 12,
            scroll_sensitivity: 1.0,
            stick_deadzone: 0.15,
            grab_depth_speed: 1.2,
            grab_scale_speed: 2.0,
            grab_min_distance: 0.3,
            grab_max_distance: 4.0,
            grab_smoothing: 0.65,
            pointer_smoothing: 0.70,
            haptics_enabled: true,
            haptics_intensity: 0.60,
            block_vr_input: false,
            radial_hold_ms: 280,
            radial_deadzone_px: 56,
        }
    }
}

/// VR keyboard overlay configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardConfig {
    pub layout: KeyboardLayoutKind,
    pub size: KeyboardSize,
    pub width_meters: f32,
    pub tilt_degrees: f32,
    pub haptics_intensity: f32,
    pub repeat_enabled: bool,
    pub repeat_delay_ms: u64,
    pub repeat_interval_ms: u64,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            layout: KeyboardLayoutKind::Jis,
            size: KeyboardSize::Compact,
            width_meters: 0.8,
            tilt_degrees: 25.0,
            haptics_intensity: 0.60,
            repeat_enabled: true,
            repeat_delay_ms: 400,
            repeat_interval_ms: 50,
        }
    }
}

/// Wrist watch overlay configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WristConfig {
    pub enabled: bool,
    pub hand: Hand,
    pub width_meters: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub offset_z: f32,
    pub rotation_x_deg: f32,
    pub rotation_y_deg: f32,
    pub rotation_z_deg: f32,
    pub show_angle_deg: f32,
    pub hide_angle_deg: f32,
    pub battery_poll_sec: u64,
    pub media_player_visible: bool,
}

impl Default for WristConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            hand: Hand::Left,
            width_meters: 0.12,
            offset_x: 0.0,
            offset_y: 0.04,
            offset_z: 0.06,
            rotation_x_deg: -80.0,
            rotation_y_deg: 0.0,
            rotation_z_deg: 0.0,
            show_angle_deg: 50.0,
            hide_angle_deg: 65.0,
            battery_poll_sec: 15,
            media_player_visible: false,
        }
    }
}

/// Root MVP configuration loaded from `config.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub display: DisplayConfig,
    pub performance: PerformanceConfig,
    pub input: InputConfig,
    pub keyboard: KeyboardConfig,
    pub ui: UiConfig,
    pub wrist: WristConfig,
    pub notifications: NotificationConfig,
}

impl AppConfig {
    /// Validates all field ranges and cross-field invariants.
    pub fn validate(&self) -> Result<(), ConfigError> {
        validate::validate_config(self)
    }
}
