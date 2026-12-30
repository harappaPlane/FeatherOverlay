use super::{AppConfig, ConfigError};

pub(super) fn validate_config(cfg: &AppConfig) -> Result<(), ConfigError> {
    let d = &cfg.display;
    let p = &cfg.performance;
    let i = &cfg.input;
    let k = &cfg.keyboard;
    let u = &cfg.ui;
    let w = &cfg.wrist;
    let n = &cfg.notifications;

    check_f32(&[
        ("display.diagonal_meters", d.diagonal_meters, 0.2, 10.0),
        ("display.opacity", d.opacity, 0.1, 1.0),
        (
            "input.trigger_press_threshold",
            i.trigger_press_threshold,
            0.5,
            0.99,
        ),
        (
            "input.trigger_release_threshold",
            i.trigger_release_threshold,
            0.1,
            0.94,
        ),
        ("input.scroll_sensitivity", i.scroll_sensitivity, 0.1, 10.0),
        ("input.stick_deadzone", i.stick_deadzone, 0.05, 0.5),
        ("input.grab_depth_speed", i.grab_depth_speed, 0.2, 5.0),
        ("input.grab_scale_speed", i.grab_scale_speed, 0.5, 5.0),
        ("input.grab_min_distance", i.grab_min_distance, 0.2, 1.0),
        ("input.grab_max_distance", i.grab_max_distance, 1.0, 10.0),
        ("input.grab_smoothing", i.grab_smoothing, 0.0, 0.95),
        ("input.pointer_smoothing", i.pointer_smoothing, 0.0, 0.95),
        ("input.haptics_intensity", i.haptics_intensity, 0.0, 1.0),
        ("keyboard.width_meters", k.width_meters, 0.2, 3.0),
        ("keyboard.tilt_degrees", k.tilt_degrees, 0.0, 60.0),
        ("keyboard.haptics_intensity", k.haptics_intensity, 0.0, 1.0),
        ("ui.panel_opacity", u.panel_opacity, 0.3, 1.0),
        ("ui.border_strength", u.border_strength, 0.0, 2.0),
        ("wrist.width_meters", w.width_meters, 0.05, 0.40),
        ("wrist.offset_x", w.offset_x, -1.0, 1.0),
        ("wrist.offset_y", w.offset_y, -1.0, 1.0),
        ("wrist.offset_z", w.offset_z, -1.0, 1.0),
        ("wrist.rotation_x_deg", w.rotation_x_deg, -180.0, 180.0),
        ("wrist.rotation_y_deg", w.rotation_y_deg, -180.0, 180.0),
        ("wrist.rotation_z_deg", w.rotation_z_deg, -180.0, 180.0),
        ("wrist.show_angle_deg", w.show_angle_deg, 20.0, 80.0),
        ("wrist.hide_angle_deg", w.hide_angle_deg, 25.0, 90.0),
        (
            "notifications.haptics_intensity",
            n.haptics_intensity,
            0.0,
            1.0,
        ),
    ])?;
    check_u64(&[
        ("performance.input_fps", p.input_fps as u64, 30, 240),
        ("performance.capture_fps", p.capture_fps as u64, 5, 144),
        ("performance.idle_fps", p.idle_fps as u64, 5, 30),
        (
            "input.double_click_window_ms",
            i.double_click_window_ms,
            50,
            800,
        ),
        (
            "input.double_click_snap_radius_px",
            i.double_click_snap_radius_px as u64,
            0,
            50,
        ),
        ("input.radial_hold_ms", i.radial_hold_ms, 100, 1000),
        (
            "input.radial_deadzone_px",
            i.radial_deadzone_px as u64,
            20,
            120,
        ),
        ("keyboard.repeat_delay_ms", k.repeat_delay_ms, 100, 2000),
        ("keyboard.repeat_interval_ms", k.repeat_interval_ms, 20, 500),
        ("wrist.battery_poll_sec", w.battery_poll_sec, 5, 60),
    ])?;
    if i.trigger_release_threshold > i.trigger_press_threshold - 0.05 + 1e-5 {
        return inv("trigger_release_threshold must be <= trigger_press_threshold - 0.05");
    }
    if i.grab_min_distance >= i.grab_max_distance {
        return inv("grab_min_distance must be < grab_max_distance");
    }
    if w.hide_angle_deg + 1e-5 < w.show_angle_deg + 5.0 {
        return inv("hide_angle_deg must be >= show_angle_deg + 5.0");
    }
    if u.theme.trim().is_empty() {
        return inv("ui.theme must not be empty");
    }
    Ok(())
}

fn inv(message: &'static str) -> Result<(), ConfigError> {
    Err(ConfigError::InvalidInvariant { message })
}

fn check_f32(rules: &[(&'static str, f32, f32, f32)]) -> Result<(), ConfigError> {
    for &(field, val, min, max) in rules {
        if !val.is_finite() || val < min || val > max {
            return Err(ConfigError::OutOfRange { field });
        }
    }
    Ok(())
}

fn check_u64(rules: &[(&'static str, u64, u64, u64)]) -> Result<(), ConfigError> {
    for &(field, val, min, max) in rules {
        if !(min..=max).contains(&val) {
            return Err(ConfigError::OutOfRange { field });
        }
    }
    Ok(())
}
