use crate::config::AppConfig;

use super::clamp::{
    set_grab_max_distance, set_grab_min_distance, set_trigger_press, set_trigger_release,
    set_wrist_hide_angle, set_wrist_show_angle,
};
use super::schema::SettingId;

fn set_f32(slot: &mut f32, value: f32) -> bool {
    let old = *slot;
    *slot = value;
    (old - value).abs() > 1e-5
}

fn set_u64(slot: &mut u64, value: f32) -> bool {
    let next = value.round() as u64;
    let old = *slot;
    *slot = next;
    old != next
}

fn set_u32(slot: &mut u32, value: f32) -> bool {
    let next = value.round() as u32;
    let old = *slot;
    *slot = next;
    old != next
}

pub(super) fn apply_slider_value(id: SettingId, value: f32, cfg: &mut AppConfig) -> bool {
    use SettingId::*;
    match id {
        UiPanelOpacity => set_f32(&mut cfg.ui.panel_opacity, value),
        UiBorderStrength => set_f32(&mut cfg.ui.border_strength, value),
        DisplayDiagonalMeters => set_f32(&mut cfg.display.diagonal_meters, value),
        DisplayOpacity => set_f32(&mut cfg.display.opacity, value),
        InputTriggerPress => set_trigger_press(cfg, value),
        InputTriggerRelease => set_trigger_release(cfg, value),
        InputDoubleClickWindowMs => set_u64(&mut cfg.input.double_click_window_ms, value),
        InputDoubleClickSnapRadiusPx => set_u32(&mut cfg.input.double_click_snap_radius_px, value),
        InputScrollSensitivity => set_f32(&mut cfg.input.scroll_sensitivity, value),
        InputStickDeadzone => set_f32(&mut cfg.input.stick_deadzone, value),
        InputPointerSmoothing => set_f32(&mut cfg.input.pointer_smoothing, value),
        InputGrabDepthSpeed => set_f32(&mut cfg.input.grab_depth_speed, value),
        InputGrabScaleSpeed => set_f32(&mut cfg.input.grab_scale_speed, value),
        InputGrabMinDistance => set_grab_min_distance(cfg, value),
        InputGrabMaxDistance => set_grab_max_distance(cfg, value),
        InputGrabSmoothing => set_f32(&mut cfg.input.grab_smoothing, value),
        InputHapticsIntensity => set_f32(&mut cfg.input.haptics_intensity, value),
        InputRadialHoldMs => set_u64(&mut cfg.input.radial_hold_ms, value),
        InputRadialDeadzonePx => set_u32(&mut cfg.input.radial_deadzone_px, value),
        KeyboardWidthMeters => set_f32(&mut cfg.keyboard.width_meters, value),
        KeyboardTiltDegrees => set_f32(&mut cfg.keyboard.tilt_degrees, value),
        KeyboardHapticsIntensity => set_f32(&mut cfg.keyboard.haptics_intensity, value),
        KeyboardRepeatDelayMs => set_u64(&mut cfg.keyboard.repeat_delay_ms, value),
        KeyboardRepeatIntervalMs => set_u64(&mut cfg.keyboard.repeat_interval_ms, value),
        WristWidthMeters => set_f32(&mut cfg.wrist.width_meters, value),
        WristShowAngleDeg => set_wrist_show_angle(cfg, value),
        WristHideAngleDeg => set_wrist_hide_angle(cfg, value),
        WristBatteryPollSec => set_u64(&mut cfg.wrist.battery_poll_sec, value),
        NotificationsHapticsIntensity => set_f32(&mut cfg.notifications.haptics_intensity, value),
        PerfInputFps => set_u32(&mut cfg.performance.input_fps, value),
        PerfCaptureFps => set_u32(&mut cfg.performance.capture_fps, value),
        PerfIdleFps => set_u32(&mut cfg.performance.idle_fps, value),
        _ => false,
    }
}
