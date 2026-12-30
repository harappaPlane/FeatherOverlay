use super::schema::{
    SettingFooterKind, SettingGroupDef, SettingGroupKind, SettingId, SettingsCategory,
};
use SettingId::*;

const fn group(kind: SettingGroupKind, footer: Option<SettingFooterKind>) -> SettingGroupDef {
    SettingGroupDef { kind, footer }
}

const UI_MAIN_IDS: &[SettingId] = &[
    UiLanguage,
    UiReduceTransparency,
    UiPanelOpacity,
    UiBorderStrength,
];
static UI_GROUPS: [SettingGroupDef; 2] = [
    group(
        SettingGroupKind::Settings(UI_MAIN_IDS),
        Some(SettingFooterKind::ReduceTransparencyNote),
    ),
    group(SettingGroupKind::ThemePicker, None),
];

const DISPLAY_IDS: &[SettingId] = &[DisplayDiagonalMeters, DisplayOpacity, DisplayShowLaserBeam];
static DISPLAY_GROUPS: [SettingGroupDef; 2] = [
    group(SettingGroupKind::Settings(DISPLAY_IDS), None),
    group(SettingGroupKind::MonitorPicker, None),
];

const INPUT_POINTER_IDS: &[SettingId] = &[
    InputTriggerPress,
    InputTriggerRelease,
    InputDoubleClickWindowMs,
    InputDoubleClickSnapRadiusPx,
    InputScrollSensitivity,
    InputStickDeadzone,
    InputPointerSmoothing,
];
const INPUT_GRAB_IDS: &[SettingId] = &[
    InputGrabDepthSpeed,
    InputGrabScaleSpeed,
    InputGrabMinDistance,
    InputGrabMaxDistance,
    InputGrabSmoothing,
];
const INPUT_HAPTIC_IDS: &[SettingId] = &[
    InputHapticsEnabled,
    InputHapticsIntensity,
    InputBlockVrInput,
    InputRadialHoldMs,
    InputRadialDeadzonePx,
];
static INPUT_GROUPS: [SettingGroupDef; 3] = [
    group(SettingGroupKind::Settings(INPUT_POINTER_IDS), None),
    group(SettingGroupKind::Settings(INPUT_GRAB_IDS), None),
    group(SettingGroupKind::Settings(INPUT_HAPTIC_IDS), None),
];

const KEYBOARD_LAYOUT_IDS: &[SettingId] = &[
    KeyboardLayout,
    KeyboardSize,
    KeyboardWidthMeters,
    KeyboardTiltDegrees,
];
const KEYBOARD_REPEAT_IDS: &[SettingId] = &[
    KeyboardHapticsIntensity,
    KeyboardRepeatEnabled,
    KeyboardRepeatDelayMs,
    KeyboardRepeatIntervalMs,
];
static KEYBOARD_GROUPS: [SettingGroupDef; 2] = [
    group(SettingGroupKind::Settings(KEYBOARD_LAYOUT_IDS), None),
    group(SettingGroupKind::Settings(KEYBOARD_REPEAT_IDS), None),
];

const WRIST_IDS: &[SettingId] = &[
    WristEnabled,
    WristHand,
    WristWidthMeters,
    WristMediaPlayerVisible,
    WristShowAngleDeg,
    WristHideAngleDeg,
    WristBatteryPollSec,
];
static WRIST_GROUPS: [SettingGroupDef; 1] = [group(
    SettingGroupKind::Settings(WRIST_IDS),
    Some(SettingFooterKind::WristDisabledWarning),
)];

const NOTIFICATION_IDS: &[SettingId] = &[NotificationsEnabled, NotificationsHapticsIntensity];
static NOTIFICATION_GROUPS: [SettingGroupDef; 2] = [
    group(SettingGroupKind::Settings(NOTIFICATION_IDS), None),
    group(SettingGroupKind::BlockedApps, None),
];

const PERFORMANCE_IDS: &[SettingId] = &[PerfInputFps, PerfCaptureFps, PerfIdleFps];
static PERFORMANCE_GROUPS: [SettingGroupDef; 1] =
    [group(SettingGroupKind::Settings(PERFORMANCE_IDS), None)];

#[must_use]
pub const fn category_groups(cat: SettingsCategory) -> &'static [SettingGroupDef] {
    match cat {
        SettingsCategory::Ui => &UI_GROUPS,
        SettingsCategory::Display => &DISPLAY_GROUPS,
        SettingsCategory::Input => &INPUT_GROUPS,
        SettingsCategory::Keyboard => &KEYBOARD_GROUPS,
        SettingsCategory::Wrist => &WRIST_GROUPS,
        SettingsCategory::Notifications => &NOTIFICATION_GROUPS,
        SettingsCategory::Performance => &PERFORMANCE_GROUPS,
    }
}
