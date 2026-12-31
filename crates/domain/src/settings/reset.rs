use crate::config::{
    AppConfig, DisplayConfig, InputConfig, KeyboardConfig, NotificationConfig, PerformanceConfig,
    UiConfig, WristConfig,
};

use super::apply::SettingChangeFlags;
use super::schema::SettingsCategory;

fn f32_differs(a: f32, b: f32) -> bool {
    (a - b).abs() > 1e-5
}

/// Resets the sub-configuration owned by `cat` to its `Default`, returning side-effect flags.
#[must_use]
pub fn reset_category(cat: SettingsCategory, cfg: &mut AppConfig) -> SettingChangeFlags {
    let prev = *cfg;
    match cat {
        SettingsCategory::Ui => cfg.ui = UiConfig::default(),
        SettingsCategory::Display => cfg.display = DisplayConfig::default(),
        SettingsCategory::Input => cfg.input = InputConfig::default(),
        SettingsCategory::Keyboard => cfg.keyboard = KeyboardConfig::default(),
        SettingsCategory::Wrist => cfg.wrist = WristConfig::default(),
        SettingsCategory::Notifications => cfg.notifications = NotificationConfig::default(),
        SettingsCategory::Performance => cfg.performance = PerformanceConfig::default(),
    }
    if *cfg == prev {
        return SettingChangeFlags::default();
    }
    let mut flags = SettingChangeFlags {
        changed: true,
        ..SettingChangeFlags::default()
    };
    match cat {
        SettingsCategory::Ui => {
            flags.bars_dirty = true;
            flags.language = prev.ui.language != cfg.ui.language;
        }
        SettingsCategory::Display => {
            flags.windows_size =
                f32_differs(prev.display.diagonal_meters, cfg.display.diagonal_meters);
            flags.window_opacity = f32_differs(prev.display.opacity, cfg.display.opacity);
        }
        SettingsCategory::Input => {}
        SettingsCategory::Keyboard => {
            flags.keyboard_layout = prev.keyboard.layout != cfg.keyboard.layout
                || prev.keyboard.size != cfg.keyboard.size;
            flags.keyboard_pose =
                f32_differs(prev.keyboard.width_meters, cfg.keyboard.width_meters)
                    || f32_differs(prev.keyboard.tilt_degrees, cfg.keyboard.tilt_degrees);
            flags.repeat_clear = prev.keyboard.repeat_enabled != cfg.keyboard.repeat_enabled
                || prev.keyboard.repeat_delay_ms != cfg.keyboard.repeat_delay_ms
                || prev.keyboard.repeat_interval_ms != cfg.keyboard.repeat_interval_ms;
        }
        SettingsCategory::Wrist => flags.wrist_dirty = true,
        SettingsCategory::Notifications | SettingsCategory::Performance => {}
    }
    flags
}
