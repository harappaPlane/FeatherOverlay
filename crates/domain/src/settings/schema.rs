/// Top-level navigation category in the settings panel sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsCategory {
    Ui,
    Display,
    Input,
    Keyboard,
    Wrist,
    Notifications,
    Performance,
}

pub const ALL_SETTINGS_CATEGORIES: [SettingsCategory; 7] = [
    SettingsCategory::Ui,
    SettingsCategory::Display,
    SettingsCategory::Input,
    SettingsCategory::Keyboard,
    SettingsCategory::Wrist,
    SettingsCategory::Notifications,
    SettingsCategory::Performance,
];

/// Identifiers for the 44 configuration controls exposed by the settings panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingId {
    UiLanguage,
    UiReduceTransparency,
    UiPanelOpacity,
    UiBorderStrength,
    DisplayDiagonalMeters,
    DisplayOpacity,
    DisplayShowLaserBeam,
    InputTriggerPress,
    InputTriggerRelease,
    InputDoubleClickWindowMs,
    InputDoubleClickSnapRadiusPx,
    InputScrollSensitivity,
    InputStickDeadzone,
    InputPointerSmoothing,
    InputGrabDepthSpeed,
    InputGrabScaleSpeed,
    InputGrabMinDistance,
    InputGrabMaxDistance,
    InputGrabSmoothing,
    InputHapticsEnabled,
    InputHapticsIntensity,
    InputBlockVrInput,
    InputRadialHoldMs,
    InputRadialDeadzonePx,
    KeyboardLayout,
    KeyboardSize,
    KeyboardWidthMeters,
    KeyboardTiltDegrees,
    KeyboardHapticsIntensity,
    KeyboardRepeatEnabled,
    KeyboardRepeatDelayMs,
    KeyboardRepeatIntervalMs,
    WristEnabled,
    WristHand,
    WristWidthMeters,
    WristMediaPlayerVisible,
    WristShowAngleDeg,
    WristHideAngleDeg,
    WristBatteryPollSec,
    NotificationsEnabled,
    NotificationsHapticsIntensity,
    PerfInputFps,
    PerfCaptureFps,
    PerfIdleFps,
}

/// Widget family used to render and interact with a setting row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlKind {
    Switch,
    Slider { min: f32, max: f32, step: f32 },
    Segment { count: u8 },
}

/// Contextual informational footer shown under a settings group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingFooterKind {
    ReduceTransparencyNote,
    WristDisabledWarning,
}

/// Body content variant of a settings group card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingGroupKind {
    Settings(&'static [SettingId]),
    ThemePicker,
    MonitorPicker,
    BlockedApps,
}

/// Descriptor of a single group card within a category page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingGroupDef {
    pub kind: SettingGroupKind,
    pub footer: Option<SettingFooterKind>,
}
