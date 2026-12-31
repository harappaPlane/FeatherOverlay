use core::fmt::Write;

use domain::{AppConfig, Language, SettingId};

use crate::i18n::SettingsStrings;
use crate::wrist::text::StackStr;

pub(crate) type ValueBuf = StackStr<48>;

fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn percent(v: f32) -> i32 {
    (finite(v).clamp(0.0, 1.0) * 100.0).round() as i32
}

fn write_pct(buf: &mut ValueBuf, v: f32) {
    let _ = write!(buf, "{}%", percent(v));
}

fn write_ms(buf: &mut ValueBuf, ms: u64, lang: Language) {
    match lang {
        Language::Ja => {
            let _ = write!(buf, "{ms}ms");
        }
        Language::En => {
            let _ = write!(buf, "{ms} ms");
        }
    }
}

fn write_px(buf: &mut ValueBuf, px: u32, lang: Language) {
    match lang {
        Language::Ja => {
            let _ = write!(buf, "{px}px");
        }
        Language::En => {
            let _ = write!(buf, "{px} px");
        }
    }
}

fn write_sec(buf: &mut ValueBuf, sec: u64, lang: Language) {
    match lang {
        Language::Ja => {
            let _ = write!(buf, "{sec}秒");
        }
        Language::En => {
            let _ = write!(buf, "{sec} s");
        }
    }
}

fn write_m(buf: &mut ValueBuf, m: f32) {
    let _ = write!(buf, "{:.2} m", finite(m));
}

fn write_deg(buf: &mut ValueBuf, deg: f32) {
    let _ = write!(buf, "{:.0}°", finite(deg));
}

fn write_times(buf: &mut ValueBuf, v: f32, decimals: usize) {
    let v = finite(v);
    match decimals {
        1 => {
            let _ = write!(buf, "{v:.1}×");
        }
        _ => {
            let _ = write!(buf, "{v:.2}×");
        }
    }
}

/// Formats the current value label for slider `id` into `buf`.
pub(crate) fn format_value<'a>(
    id: SettingId,
    cfg: &AppConfig,
    s: &SettingsStrings,
    lang: Language,
    buf: &'a mut ValueBuf,
) -> &'a str {
    let i = &cfg.input;
    let k = &cfg.keyboard;
    let w = &cfg.wrist;
    match id {
        SettingId::UiPanelOpacity => write_pct(buf, cfg.ui.panel_opacity),
        SettingId::UiBorderStrength => write_times(buf, cfg.ui.border_strength, 2),
        SettingId::DisplayDiagonalMeters => write_m(buf, cfg.display.diagonal_meters),
        SettingId::DisplayOpacity => write_pct(buf, cfg.display.opacity),
        SettingId::InputTriggerPress => write_pct(buf, i.trigger_press_threshold),
        SettingId::InputTriggerRelease => write_pct(buf, i.trigger_release_threshold),
        SettingId::InputDoubleClickWindowMs => write_ms(buf, i.double_click_window_ms, lang),
        SettingId::InputDoubleClickSnapRadiusPx => {
            write_px(buf, i.double_click_snap_radius_px, lang)
        }
        SettingId::InputScrollSensitivity => write_times(buf, i.scroll_sensitivity, 1),
        SettingId::InputStickDeadzone => write_pct(buf, i.stick_deadzone),
        SettingId::InputPointerSmoothing => write_pct(buf, i.pointer_smoothing),
        SettingId::InputGrabDepthSpeed => write_times(buf, i.grab_depth_speed, 1),
        SettingId::InputGrabScaleSpeed => write_times(buf, i.grab_scale_speed, 1),
        SettingId::InputGrabMinDistance => write_m(buf, i.grab_min_distance),
        SettingId::InputGrabMaxDistance => write_m(buf, i.grab_max_distance),
        SettingId::InputGrabSmoothing => write_pct(buf, i.grab_smoothing),
        SettingId::InputHapticsIntensity => write_pct(buf, i.haptics_intensity),
        SettingId::InputRadialHoldMs => write_ms(buf, i.radial_hold_ms, lang),
        SettingId::InputRadialDeadzonePx => write_px(buf, i.radial_deadzone_px, lang),
        SettingId::KeyboardWidthMeters => write_m(buf, k.width_meters),
        SettingId::KeyboardTiltDegrees => write_deg(buf, k.tilt_degrees),
        SettingId::KeyboardHapticsIntensity => write_pct(buf, k.haptics_intensity),
        SettingId::KeyboardRepeatDelayMs => write_ms(buf, k.repeat_delay_ms, lang),
        SettingId::KeyboardRepeatIntervalMs => {
            let ms = k.repeat_interval_ms;
            let rate = if ms == 0 {
                0
            } else {
                (1000.0 / ms as f32).round() as u32
            };
            let suffix = s.repeat_rate_suffix.as_str();
            match lang {
                Language::Ja => {
                    let _ = write!(buf, "{ms}ms（{rate}{suffix}）");
                }
                Language::En => {
                    let _ = write!(buf, "{ms} ms ({rate}{suffix})");
                }
            }
        }
        SettingId::WristWidthMeters => write_m(buf, w.width_meters),
        SettingId::WristShowAngleDeg => write_deg(buf, w.show_angle_deg),
        SettingId::WristHideAngleDeg => write_deg(buf, w.hide_angle_deg),
        SettingId::WristBatteryPollSec => write_sec(buf, w.battery_poll_sec, lang),
        SettingId::NotificationsHapticsIntensity => {
            write_pct(buf, cfg.notifications.haptics_intensity)
        }
        SettingId::PerfInputFps => {
            let _ = write!(buf, "{} Hz", cfg.performance.input_fps);
        }
        SettingId::PerfCaptureFps => {
            let _ = write!(buf, "{} FPS", cfg.performance.capture_fps);
        }
        SettingId::PerfIdleFps => {
            let _ = write!(buf, "{} FPS", cfg.performance.idle_fps);
        }
        _ => {}
    }
    buf.as_str()
}
