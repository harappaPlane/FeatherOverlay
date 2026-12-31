use crate::config::AppConfig;

pub const UI_TRIGGER_PRESS_MIN: f32 = 0.50;
pub const UI_TRIGGER_PRESS_MAX: f32 = 0.90;
pub const UI_TRIGGER_RELEASE_MIN: f32 = 0.10;
pub const UI_TRIGGER_RELEASE_MAX: f32 = 0.85;
pub const UI_TRIGGER_HYSTERESIS_GAP: f32 = 0.05;

fn differs(a: f32, b: f32) -> bool {
    (a - b).abs() > 1e-5
}

/// Clamps `trigger_press_threshold` and restores the release hysteresis invariant.
pub fn set_trigger_press(cfg: &mut AppConfig, v: f32) -> bool {
    if !v.is_finite() {
        return false;
    }
    let old_press = cfg.input.trigger_press_threshold;
    let old_release = cfg.input.trigger_release_threshold;
    let press = v.clamp(UI_TRIGGER_PRESS_MIN, UI_TRIGGER_PRESS_MAX);
    cfg.input.trigger_press_threshold = press;
    if cfg.input.trigger_release_threshold > press - UI_TRIGGER_HYSTERESIS_GAP {
        cfg.input.trigger_release_threshold =
            (press - UI_TRIGGER_HYSTERESIS_GAP).max(UI_TRIGGER_RELEASE_MIN);
    }
    differs(old_press, cfg.input.trigger_press_threshold)
        || differs(old_release, cfg.input.trigger_release_threshold)
}

/// Clamps `trigger_release_threshold` and restores the release hysteresis invariant.
pub fn set_trigger_release(cfg: &mut AppConfig, v: f32) -> bool {
    if !v.is_finite() {
        return false;
    }
    let old_press = cfg.input.trigger_press_threshold;
    let old_release = cfg.input.trigger_release_threshold;
    cfg.input.trigger_release_threshold = v.clamp(UI_TRIGGER_RELEASE_MIN, UI_TRIGGER_RELEASE_MAX);
    if cfg.input.trigger_release_threshold
        > cfg.input.trigger_press_threshold - UI_TRIGGER_HYSTERESIS_GAP
    {
        let press = (cfg.input.trigger_release_threshold + UI_TRIGGER_HYSTERESIS_GAP)
            .min(UI_TRIGGER_PRESS_MAX);
        cfg.input.trigger_press_threshold = press;
        if cfg.input.trigger_release_threshold > press - UI_TRIGGER_HYSTERESIS_GAP {
            cfg.input.trigger_release_threshold = (press - UI_TRIGGER_HYSTERESIS_GAP)
                .clamp(UI_TRIGGER_RELEASE_MIN, UI_TRIGGER_RELEASE_MAX);
        }
    }
    differs(old_press, cfg.input.trigger_press_threshold)
        || differs(old_release, cfg.input.trigger_release_threshold)
}

/// Clamps `grab_min_distance` and restores `min < max`.
pub fn set_grab_min_distance(cfg: &mut AppConfig, v: f32) -> bool {
    if !v.is_finite() {
        return false;
    }
    let old_min = cfg.input.grab_min_distance;
    let old_max = cfg.input.grab_max_distance;
    let min = v.clamp(0.20, 1.00);
    cfg.input.grab_min_distance = min;
    if min >= cfg.input.grab_max_distance {
        cfg.input.grab_max_distance = (min + 0.10).clamp(1.00, 10.00);
    }
    differs(old_min, cfg.input.grab_min_distance) || differs(old_max, cfg.input.grab_max_distance)
}

/// Clamps `grab_max_distance` and restores `min < max`.
pub fn set_grab_max_distance(cfg: &mut AppConfig, v: f32) -> bool {
    if !v.is_finite() {
        return false;
    }
    let old_min = cfg.input.grab_min_distance;
    let old_max = cfg.input.grab_max_distance;
    let max_v = v.clamp(1.00, 10.00);
    cfg.input.grab_max_distance = max_v;
    if cfg.input.grab_min_distance >= max_v {
        cfg.input.grab_min_distance = (max_v - 0.10).clamp(0.20, 1.00);
    }
    differs(old_min, cfg.input.grab_min_distance) || differs(old_max, cfg.input.grab_max_distance)
}

/// Clamps `wrist.show_angle_deg` and restores `hide >= show + 5`.
pub fn set_wrist_show_angle(cfg: &mut AppConfig, v: f32) -> bool {
    if !v.is_finite() {
        return false;
    }
    let old_show = cfg.wrist.show_angle_deg;
    let old_hide = cfg.wrist.hide_angle_deg;
    let show = v.clamp(20.0, 80.0);
    cfg.wrist.show_angle_deg = show;
    if cfg.wrist.hide_angle_deg < show + 5.0 {
        cfg.wrist.hide_angle_deg = (show + 5.0).min(90.0);
    }
    differs(old_show, cfg.wrist.show_angle_deg) || differs(old_hide, cfg.wrist.hide_angle_deg)
}

/// Clamps `wrist.hide_angle_deg` and restores `hide >= show + 5`.
pub fn set_wrist_hide_angle(cfg: &mut AppConfig, v: f32) -> bool {
    if !v.is_finite() {
        return false;
    }
    let old_show = cfg.wrist.show_angle_deg;
    let old_hide = cfg.wrist.hide_angle_deg;
    let hide = v.clamp(25.0, 90.0);
    cfg.wrist.hide_angle_deg = hide;
    if hide < cfg.wrist.show_angle_deg + 5.0 {
        cfg.wrist.show_angle_deg = (hide - 5.0).max(20.0);
    }
    differs(old_show, cfg.wrist.show_angle_deg) || differs(old_hide, cfg.wrist.hide_angle_deg)
}
