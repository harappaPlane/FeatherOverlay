use crate::types::WristButtonAction;

/// Button region on the wrist watch UI in normalized UV `[0, 1]^2` coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristButtonDef {
    pub action: WristButtonAction,
    pub label: &'static str,
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

const fn btn(
    action: WristButtonAction,
    label: &'static str,
    u_min: f32,
    v_min: f32,
    u_max: f32,
    v_max: f32,
) -> WristButtonDef {
    WristButtonDef {
        action,
        label,
        u_min,
        v_min,
        u_max,
        v_max,
    }
}

/// Launcher view buttons (bottom 60% of the wrist watch; top 40% shows clock & batteries).
pub const LAUNCHER_BUTTONS: &[WristButtonDef] = &[
    btn(
        WristButtonAction::ToggleDesktop,
        "Show/Hide",
        0.04,
        0.40,
        0.48,
        0.56,
    ),
    btn(
        WristButtonAction::SwitchMonitor,
        "Monitor",
        0.52,
        0.40,
        0.96,
        0.56,
    ),
    btn(
        WristButtonAction::ResetPose,
        "Reset Pose",
        0.04,
        0.60,
        0.48,
        0.76,
    ),
    btn(
        WristButtonAction::ToggleKeyboard,
        "Keyboard",
        0.52,
        0.60,
        0.96,
        0.76,
    ),
    btn(
        WristButtonAction::ToggleQuickSettings,
        "Settings",
        0.04,
        0.80,
        0.96,
        0.96,
    ),
];

/// Quick-settings panel buttons.
pub const QUICK_SETTINGS_BUTTONS: &[WristButtonDef] = &[
    btn(
        WristButtonAction::ToggleQuickSettings,
        "Back",
        0.04,
        0.04,
        0.30,
        0.18,
    ),
    btn(
        WristButtonAction::CycleCaptureFps,
        "FPS",
        0.04,
        0.22,
        0.96,
        0.35,
    ),
    btn(
        WristButtonAction::AdjustDiagonal(-1),
        "Size -",
        0.04,
        0.38,
        0.48,
        0.51,
    ),
    btn(
        WristButtonAction::AdjustDiagonal(1),
        "Size +",
        0.52,
        0.38,
        0.96,
        0.51,
    ),
    btn(
        WristButtonAction::AdjustOpacity(-1),
        "Alpha -",
        0.04,
        0.54,
        0.48,
        0.67,
    ),
    btn(
        WristButtonAction::AdjustOpacity(1),
        "Alpha +",
        0.52,
        0.54,
        0.96,
        0.67,
    ),
    btn(
        WristButtonAction::ToggleWristHand,
        "Hand L/R",
        0.04,
        0.70,
        0.96,
        0.83,
    ),
    btn(
        WristButtonAction::ToggleKeyboardLayout,
        "JIS / US",
        0.04,
        0.85,
        0.96,
        0.98,
    ),
];
