use domain::{SettingId, SettingsCategory};

use crate::IconId;
use crate::i18n::SettingsStrings;

pub(super) fn category_title(cat: SettingsCategory, s: &SettingsStrings) -> &str {
    match cat {
        SettingsCategory::Ui => &s.cat_ui,
        SettingsCategory::Display => &s.cat_display,
        SettingsCategory::Input => &s.cat_input,
        SettingsCategory::Keyboard => &s.cat_keyboard,
        SettingsCategory::Wrist => &s.cat_wrist,
        SettingsCategory::Notifications => &s.cat_notifications,
        SettingsCategory::Performance => &s.cat_performance,
    }
}

pub(super) fn category_subtitle(cat: SettingsCategory, s: &SettingsStrings) -> &str {
    match cat {
        SettingsCategory::Ui => &s.cat_ui_sub,
        SettingsCategory::Display => &s.cat_display_sub,
        SettingsCategory::Input => &s.cat_input_sub,
        SettingsCategory::Keyboard => &s.cat_keyboard_sub,
        SettingsCategory::Wrist => &s.cat_wrist_sub,
        SettingsCategory::Notifications => &s.cat_notifications_sub,
        SettingsCategory::Performance => &s.cat_performance_sub,
    }
}

pub(super) const fn category_icon(cat: SettingsCategory) -> IconId {
    match cat {
        SettingsCategory::Ui => IconId::Palette,
        SettingsCategory::Display => IconId::Monitor,
        SettingsCategory::Input => IconId::Pointer,
        SettingsCategory::Keyboard => IconId::Keyboard,
        SettingsCategory::Wrist => IconId::Watch,
        SettingsCategory::Notifications => IconId::Bell,
        SettingsCategory::Performance => IconId::Gauge,
    }
}

pub(super) fn group_title(cat: SettingsCategory, group_index: usize, s: &SettingsStrings) -> &str {
    use SettingsCategory::{Display, Input, Keyboard, Notifications, Performance, Ui, Wrist};
    match (cat, group_index) {
        (Ui, 0) => &s.group_general,
        (Ui, _) => &s.group_theme,
        (Display, 0) => &s.group_display,
        (Display, _) => &s.group_monitor,
        (Input, 0) => &s.group_pointer,
        (Input, 1) => &s.group_grab,
        (Input, _) => &s.group_haptics_radial,
        (Keyboard, 0) => &s.group_layout,
        (Keyboard, _) => &s.group_repeat,
        (Wrist, _) => &s.group_wrist_watch,
        (Notifications, 0) => &s.group_notifications,
        (Notifications, _) => &s.group_blocked_apps,
        (Performance, _) => &s.group_frame_rates,
    }
}

pub(super) fn setting_label(id: SettingId, s: &SettingsStrings) -> &str {
    use SettingId::*;
    match id {
        UiLanguage => &s.setting_ui_language,
        UiReduceTransparency => &s.setting_ui_reduce_transparency,
        UiPanelOpacity => &s.setting_ui_panel_opacity,
        UiBorderStrength => &s.setting_ui_border_strength,
        DisplayDiagonalMeters => &s.setting_display_diagonal_meters,
        DisplayOpacity => &s.setting_display_opacity,
        DisplayShowLaserBeam => &s.setting_display_show_laser_beam,
        InputTriggerPress => &s.setting_input_trigger_press,
        InputTriggerRelease => &s.setting_input_trigger_release,
        InputDoubleClickWindowMs => &s.setting_input_double_click_window_ms,
        InputDoubleClickSnapRadiusPx => &s.setting_input_double_click_snap_radius_px,
        InputScrollSensitivity => &s.setting_input_scroll_sensitivity,
        InputStickDeadzone => &s.setting_input_stick_deadzone,
        InputPointerSmoothing => &s.setting_input_pointer_smoothing,
        InputGrabDepthSpeed => &s.setting_input_grab_depth_speed,
        InputGrabScaleSpeed => &s.setting_input_grab_scale_speed,
        InputGrabMinDistance => &s.setting_input_grab_min_distance,
        InputGrabMaxDistance => &s.setting_input_grab_max_distance,
        InputGrabSmoothing => &s.setting_input_grab_smoothing,
        InputHapticsEnabled => &s.setting_input_haptics_enabled,
        InputHapticsIntensity => &s.setting_input_haptics_intensity,
        InputBlockVrInput => &s.setting_input_block_vr_input,
        InputRadialHoldMs => &s.setting_input_radial_hold_ms,
        InputRadialDeadzonePx => &s.setting_input_radial_deadzone_px,
        KeyboardLayout => &s.setting_keyboard_layout,
        KeyboardSize => &s.setting_keyboard_size,
        KeyboardWidthMeters => &s.setting_keyboard_width_meters,
        KeyboardTiltDegrees => &s.setting_keyboard_tilt_degrees,
        KeyboardHapticsIntensity => &s.setting_keyboard_haptics_intensity,
        KeyboardRepeatEnabled => &s.setting_keyboard_repeat_enabled,
        KeyboardRepeatDelayMs => &s.setting_keyboard_repeat_delay_ms,
        KeyboardRepeatIntervalMs => &s.setting_keyboard_repeat_interval_ms,
        WristEnabled => &s.setting_wrist_enabled,
        WristHand => &s.setting_wrist_hand,
        WristWidthMeters => &s.setting_wrist_width_meters,
        WristMediaPlayerVisible => &s.setting_wrist_media_player_visible,
        WristShowAngleDeg => &s.setting_wrist_show_angle_deg,
        WristHideAngleDeg => &s.setting_wrist_hide_angle_deg,
        WristBatteryPollSec => &s.setting_wrist_battery_poll_sec,
        NotificationsEnabled => &s.setting_notifications_enabled,
        NotificationsHapticsIntensity => &s.setting_notifications_haptics_intensity,
        PerfInputFps => &s.setting_perf_input_fps,
        PerfCaptureFps => &s.setting_perf_capture_fps,
        PerfIdleFps => &s.setting_perf_idle_fps,
    }
}

pub(super) fn segment_label(id: SettingId, idx: u8, s: &SettingsStrings) -> &str {
    match id {
        SettingId::UiLanguage => {
            if idx == 0 {
                &s.lang_ja
            } else {
                &s.lang_en
            }
        }
        SettingId::KeyboardLayout => {
            if idx == 0 {
                &s.layout_jis
            } else {
                &s.layout_us
            }
        }
        SettingId::KeyboardSize => match idx {
            0 => &s.size_min,
            1 => &s.size_mid,
            _ => &s.size_full,
        },
        SettingId::WristHand => {
            if idx == 0 {
                &s.hand_left
            } else {
                &s.hand_right
            }
        }
        _ => "",
    }
}
