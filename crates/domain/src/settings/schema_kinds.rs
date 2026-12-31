use crate::config::{AppConfig, Language};
use crate::types::{Hand, KeyboardLayoutKind, KeyboardSize as KeyboardSizePreset};

use super::clamp::{
    UI_TRIGGER_PRESS_MAX, UI_TRIGGER_PRESS_MIN, UI_TRIGGER_RELEASE_MAX, UI_TRIGGER_RELEASE_MIN,
};
use super::schema::{ControlKind, SettingId};

const fn slider(min: f32, max: f32, step: f32) -> ControlKind {
    ControlKind::Slider { min, max, step }
}

#[must_use]
pub const fn setting_control_kind(id: SettingId) -> ControlKind {
    use SettingId::*;
    match id {
        UiLanguage => ControlKind::Segment { count: 2 },
        UiReduceTransparency => ControlKind::Switch,
        UiPanelOpacity => slider(0.3, 1.0, 0.01),
        UiBorderStrength => slider(0.0, 2.0, 0.05),
        DisplayDiagonalMeters => slider(0.2, 10.0, 0.05),
        DisplayOpacity => slider(0.1, 1.0, 0.01),
        DisplayShowLaserBeam => ControlKind::Switch,
        InputTriggerPress => slider(UI_TRIGGER_PRESS_MIN, UI_TRIGGER_PRESS_MAX, 0.01),
        InputTriggerRelease => slider(UI_TRIGGER_RELEASE_MIN, UI_TRIGGER_RELEASE_MAX, 0.01),
        InputDoubleClickWindowMs => slider(50.0, 800.0, 10.0),
        InputDoubleClickSnapRadiusPx => slider(0.0, 50.0, 1.0),
        InputScrollSensitivity => slider(0.1, 10.0, 0.1),
        InputStickDeadzone => slider(0.05, 0.5, 0.01),
        InputPointerSmoothing => slider(0.0, 0.95, 0.01),
        InputGrabDepthSpeed => slider(0.2, 5.0, 0.1),
        InputGrabScaleSpeed => slider(0.5, 5.0, 0.1),
        InputGrabMinDistance => slider(0.2, 1.0, 0.05),
        InputGrabMaxDistance => slider(1.0, 10.0, 0.1),
        InputGrabSmoothing => slider(0.0, 0.95, 0.01),
        InputHapticsEnabled => ControlKind::Switch,
        InputHapticsIntensity => slider(0.0, 1.0, 0.05),
        InputBlockVrInput => ControlKind::Switch,
        InputRadialHoldMs => slider(100.0, 1000.0, 10.0),
        InputRadialDeadzonePx => slider(20.0, 120.0, 2.0),
        KeyboardLayout => ControlKind::Segment { count: 2 },
        KeyboardSize => ControlKind::Segment { count: 3 },
        KeyboardWidthMeters => slider(0.2, 3.0, 0.05),
        KeyboardTiltDegrees => slider(0.0, 60.0, 1.0),
        KeyboardHapticsIntensity => slider(0.0, 1.0, 0.05),
        KeyboardRepeatEnabled => ControlKind::Switch,
        KeyboardRepeatDelayMs => slider(100.0, 2000.0, 25.0),
        KeyboardRepeatIntervalMs => slider(20.0, 500.0, 5.0),
        WristHand => ControlKind::Segment { count: 2 },
        WristWidthMeters => slider(0.05, 0.40, 0.01),
        WristMediaPlayerVisible => ControlKind::Switch,
        WristShowAngleDeg => slider(20.0, 80.0, 1.0),
        WristHideAngleDeg => slider(25.0, 90.0, 1.0),
        WristBatteryPollSec => slider(5.0, 60.0, 1.0),
        NotificationsEnabled => ControlKind::Switch,
        NotificationsHapticsIntensity => slider(0.0, 1.0, 0.05),
        PerfInputFps => slider(30.0, 240.0, 5.0),
        PerfCaptureFps => slider(5.0, 144.0, 1.0),
        PerfIdleFps => slider(5.0, 30.0, 1.0),
    }
}

fn slider_ratio(value: f32, min: f32, max: f32) -> f32 {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || max <= min {
        return 0.0;
    }
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

#[must_use]
pub fn setting_value_ratio(id: SettingId, cfg: &AppConfig) -> f32 {
    use SettingId::*;
    let i = &cfg.input;
    let k = &cfg.keyboard;
    let w = &cfg.wrist;
    let value = match id {
        UiReduceTransparency => return f32::from(cfg.ui.reduce_transparency),
        UiLanguage => {
            return if cfg.ui.language == Language::En {
                1.0
            } else {
                0.0
            };
        }
        UiPanelOpacity => cfg.ui.panel_opacity,
        UiBorderStrength => cfg.ui.border_strength,
        DisplayDiagonalMeters => cfg.display.diagonal_meters,
        DisplayOpacity => cfg.display.opacity,
        DisplayShowLaserBeam => return f32::from(cfg.display.show_laser_beam),
        InputTriggerPress => i.trigger_press_threshold,
        InputTriggerRelease => i.trigger_release_threshold,
        InputDoubleClickWindowMs => i.double_click_window_ms as f32,
        InputDoubleClickSnapRadiusPx => i.double_click_snap_radius_px as f32,
        InputScrollSensitivity => i.scroll_sensitivity,
        InputStickDeadzone => i.stick_deadzone,
        InputPointerSmoothing => i.pointer_smoothing,
        InputGrabDepthSpeed => i.grab_depth_speed,
        InputGrabScaleSpeed => i.grab_scale_speed,
        InputGrabMinDistance => i.grab_min_distance,
        InputGrabMaxDistance => i.grab_max_distance,
        InputGrabSmoothing => i.grab_smoothing,
        InputHapticsEnabled => return f32::from(i.haptics_enabled),
        InputHapticsIntensity => i.haptics_intensity,
        InputBlockVrInput => return f32::from(i.block_vr_input),
        InputRadialHoldMs => i.radial_hold_ms as f32,
        InputRadialDeadzonePx => i.radial_deadzone_px as f32,
        KeyboardLayout => {
            return if k.layout == KeyboardLayoutKind::Us {
                1.0
            } else {
                0.0
            };
        }
        KeyboardSize => {
            return match k.size {
                KeyboardSizePreset::Minimum => 0.0,
                KeyboardSizePreset::Compact => 0.5,
                KeyboardSizePreset::FullSize => 1.0,
            };
        }
        KeyboardWidthMeters => k.width_meters,
        KeyboardTiltDegrees => k.tilt_degrees,
        KeyboardHapticsIntensity => k.haptics_intensity,
        KeyboardRepeatEnabled => return f32::from(k.repeat_enabled),
        KeyboardRepeatDelayMs => k.repeat_delay_ms as f32,
        KeyboardRepeatIntervalMs => k.repeat_interval_ms as f32,
        WristHand => return if w.hand == Hand::Right { 1.0 } else { 0.0 },
        WristWidthMeters => w.width_meters,
        WristMediaPlayerVisible => return f32::from(w.media_player_visible),
        WristShowAngleDeg => w.show_angle_deg,
        WristHideAngleDeg => w.hide_angle_deg,
        WristBatteryPollSec => w.battery_poll_sec as f32,
        NotificationsEnabled => return f32::from(cfg.notifications.enabled),
        NotificationsHapticsIntensity => cfg.notifications.haptics_intensity,
        PerfInputFps => cfg.performance.input_fps as f32,
        PerfCaptureFps => cfg.performance.capture_fps as f32,
        PerfIdleFps => cfg.performance.idle_fps as f32,
    };
    match setting_control_kind(id) {
        ControlKind::Slider { min, max, .. } => slider_ratio(value, min, max),
        ControlKind::Switch => 0.0,
        ControlKind::Segment { count } => {
            if count > 1 {
                (value / f32::from(count - 1)).clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
    }
}

#[must_use]
pub fn is_setting_disabled(id: SettingId, cfg: &AppConfig) -> bool {
    match id {
        SettingId::UiPanelOpacity => cfg.ui.reduce_transparency,
        SettingId::KeyboardRepeatDelayMs | SettingId::KeyboardRepeatIntervalMs => {
            !cfg.keyboard.repeat_enabled
        }
        _ => false,
    }
}
