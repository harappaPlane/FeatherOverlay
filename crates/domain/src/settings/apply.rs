use crate::config::{AppConfig, Language};
use crate::types::{KeyboardLayoutKind, KeyboardSize};

use super::apply_slider::apply_slider_value;
use super::schema::{ControlKind, SettingId};
use super::schema_kinds::setting_control_kind;

/// Side-effect flags returned after a setting mutation for the state layer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SettingChangeFlags {
    pub changed: bool,
    pub windows_size: bool,
    pub window_opacity: bool,
    pub keyboard_layout: bool,
    pub keyboard_pose: bool,
    pub wrist_dirty: bool,
    pub bars_dirty: bool,
    pub language: bool,
    pub repeat_clear: bool,
}

fn slider_flags(id: SettingId) -> SettingChangeFlags {
    let mut flags = SettingChangeFlags {
        changed: true,
        ..SettingChangeFlags::default()
    };
    match id {
        SettingId::UiPanelOpacity | SettingId::UiBorderStrength => flags.bars_dirty = true,
        SettingId::DisplayDiagonalMeters => flags.windows_size = true,
        SettingId::DisplayOpacity => flags.window_opacity = true,
        SettingId::KeyboardWidthMeters | SettingId::KeyboardTiltDegrees => {
            flags.keyboard_pose = true;
        }
        SettingId::KeyboardRepeatDelayMs | SettingId::KeyboardRepeatIntervalMs => {
            flags.repeat_clear = true;
        }
        SettingId::WristWidthMeters => flags.wrist_dirty = true,
        _ => {}
    }
    flags
}

#[must_use]
pub fn apply_setting_slider(id: SettingId, ratio: f32, cfg: &mut AppConfig) -> SettingChangeFlags {
    if !ratio.is_finite() {
        return SettingChangeFlags::default();
    }
    let ControlKind::Slider { min, max, step } = setting_control_kind(id) else {
        return SettingChangeFlags::default();
    };
    let ratio = ratio.clamp(0.0, 1.0);
    let raw = min + ratio * (max - min);
    if !raw.is_finite() {
        return SettingChangeFlags::default();
    }
    let snapped = if step.is_finite() && step > 0.0 {
        min + ((raw - min) / step).round() * step
    } else {
        raw
    };
    let value = snapped.clamp(min, max);
    if !value.is_finite() || !apply_slider_value(id, value, cfg) {
        return SettingChangeFlags::default();
    }
    slider_flags(id)
}

#[must_use]
pub fn apply_setting_toggle(id: SettingId, cfg: &mut AppConfig) -> SettingChangeFlags {
    let changed = match id {
        SettingId::UiReduceTransparency => {
            cfg.ui.reduce_transparency = !cfg.ui.reduce_transparency;
            true
        }
        SettingId::DisplayShowLaserBeam => {
            cfg.display.show_laser_beam = !cfg.display.show_laser_beam;
            true
        }
        SettingId::InputHapticsEnabled => {
            cfg.input.haptics_enabled = !cfg.input.haptics_enabled;
            true
        }
        SettingId::InputBlockVrInput => {
            cfg.input.block_vr_input = !cfg.input.block_vr_input;
            true
        }
        SettingId::KeyboardRepeatEnabled => {
            cfg.keyboard.repeat_enabled = !cfg.keyboard.repeat_enabled;
            true
        }
        SettingId::WristEnabled => {
            cfg.wrist.enabled = !cfg.wrist.enabled;
            true
        }
        SettingId::WristMediaPlayerVisible => {
            cfg.wrist.media_player_visible = !cfg.wrist.media_player_visible;
            true
        }
        SettingId::NotificationsEnabled => {
            cfg.notifications.enabled = !cfg.notifications.enabled;
            true
        }
        _ => false,
    };
    if !changed {
        return SettingChangeFlags::default();
    }
    let mut flags = SettingChangeFlags {
        changed: true,
        ..SettingChangeFlags::default()
    };
    match id {
        SettingId::UiReduceTransparency => flags.bars_dirty = true,
        SettingId::KeyboardRepeatEnabled => flags.repeat_clear = true,
        SettingId::WristEnabled | SettingId::WristMediaPlayerVisible => flags.wrist_dirty = true,
        _ => {}
    }
    flags
}

#[must_use]
pub fn apply_setting_segment(id: SettingId, idx: u8, cfg: &mut AppConfig) -> SettingChangeFlags {
    let mut flags = SettingChangeFlags {
        changed: true,
        ..SettingChangeFlags::default()
    };
    let changed = match id {
        SettingId::UiLanguage => {
            let next = if idx == 0 { Language::Ja } else { Language::En };
            let changed = cfg.ui.language != next;
            cfg.ui.language = next;
            changed
        }
        SettingId::KeyboardLayout => {
            let next = if idx == 0 {
                KeyboardLayoutKind::Jis
            } else {
                KeyboardLayoutKind::Us
            };
            let changed = cfg.keyboard.layout != next;
            cfg.keyboard.layout = next;
            changed
        }
        SettingId::KeyboardSize => {
            let next = match idx {
                0 => KeyboardSize::Minimum,
                1 => KeyboardSize::Compact,
                _ => KeyboardSize::FullSize,
            };
            let changed = cfg.keyboard.size != next;
            cfg.keyboard.size = next;
            changed
        }
        SettingId::WristHand => {
            let next = if idx == 0 {
                crate::types::Hand::Left
            } else {
                crate::types::Hand::Right
            };
            let changed = cfg.wrist.hand != next;
            cfg.wrist.hand = next;
            changed
        }
        _ => false,
    };
    if !changed {
        return SettingChangeFlags::default();
    }
    match id {
        SettingId::UiLanguage => flags.language = true,
        SettingId::KeyboardLayout | SettingId::KeyboardSize => flags.keyboard_layout = true,
        SettingId::WristHand => flags.wrist_dirty = true,
        _ => {}
    }
    flags
}

/// Updates `display.initial_monitor` clamped to `0..monitor_count`. Returns `true` if changed.
#[must_use]
pub fn apply_initial_monitor(index: usize, monitor_count: usize, cfg: &mut AppConfig) -> bool {
    if monitor_count == 0 {
        return false;
    }
    let next = index.min(monitor_count - 1);
    if cfg.display.initial_monitor == next {
        return false;
    }
    cfg.display.initial_monitor = next;
    true
}
