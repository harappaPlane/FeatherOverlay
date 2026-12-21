use glam::{Affine3A, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Maximum number of monitors tracked in a single virtual desktop layout.
pub const MAX_MONITORS: usize = 8;

/// Maximum number of tracked OpenVR devices reported in `FrameInput`.
pub const MAX_TRACKED_DEVICES: usize = 8;

/// Pre-allocated capacity for the per-tick command buffer.
pub const INITIAL_COMMAND_CAPACITY: usize = 64;

/// Maximum length of the laser pointer ray and fixed rigid quad (meters).
pub const MAX_RAY_LENGTH: f32 = 4.0;

/// Visual thickness of the laser beam quad (meters).
pub const LASER_WIDTH_METERS: f32 = 0.004;

/// Default placement distance in front of the HMD (meters).
pub const DEFAULT_OVERLAY_DISTANCE: f32 = 1.5;

/// Logical overlay identifier within the Phase 1 MVP system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayId {
    Desktop,
    DesktopBar,
    Keyboard,
    Wrist,
}

/// Interactive element on the bottom-center desktop control bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopBarAction {
    ToggleLock,
    ToggleMonitorPicker,
    SelectMonitor(usize),
}

/// Controller or wrist-mount handedness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    #[default]
    Left,
    Right,
}

impl Hand {
    /// Returns the opposite hand.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Mouse button emitted to Win32 `SendInput`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseBtn {
    Left,
    Right,
}

/// OpenVR tracked device role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceRole {
    Hmd,
    LeftController,
    RightController,
    Tracker(u8),
}

/// Keyboard layout selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardLayoutKind {
    #[default]
    Jis,
    Us,
}

/// Virtual keyboard size preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyboardSize {
    Minimum,
    #[default]
    Compact,
    FullSize,
}

/// Low-frequency battery status for a tracked device.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DeviceBattery {
    pub present: bool,
    pub level: f32,
    pub is_charging: bool,
}

/// Per-frame snapshot of a single controller's pose and OpenVR input actions.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ControllerSample {
    pub valid: bool,
    pub pose: Affine3A,
    pub raw_pose: Option<Affine3A>,
    pub trigger_value: f32,
    pub right_click_mod: bool,
    pub grab_pressed: bool,
    pub stick: Vec2,
    pub toggle_overlay: bool,
    pub toggle_keyboard: bool,
    pub switch_monitor: bool,
    pub reset_overlay_pose: bool,
}

impl ControllerSample {
    /// Returns the raw tracked-device pose (`/pose/raw`) used by OpenVR
    /// `SetOverlayTransformTrackedDeviceRelative`, falling back to `pose` (`/pose/tip`).
    #[must_use]
    pub const fn wrist_anchor_pose(&self) -> Affine3A {
        match self.raw_pose {
            Some(raw) => raw,
            None => self.pose,
        }
    }
}

/// Immutable per-tick input snapshot passed from the shell to `AppState::tick`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameInput {
    pub now_ms: u64,
    pub dt_secs: f32,
    pub hmd_pose: Affine3A,
    pub left: ControllerSample,
    pub right: ControllerSample,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

/// Semantic haptic pulse category emitted on overlay interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HapticKind {
    HoverTick,
    KeyPress,
    ButtonConfirm,
}

/// Actions triggered by tapping buttons on the wrist watch overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WristButtonAction {
    ToggleDesktop,
    SwitchMonitor,
    ResetPose,
    ToggleKeyboard,
    ToggleQuickSettings,
    CycleCaptureFps,
    AdjustDiagonal(i8),
    AdjustOpacity(i8),
    ToggleWristHand,
    ToggleKeyboardLayout,
}

/// Visual state of an individual VR keyboard key for differential rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyVisualState {
    #[default]
    Normal,
    Hovered,
    Pressed,
    OneShot,
    Locked,
}

/// Render state for the fixed-size rigid 2D laser billboard quad and hit dot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaserVisual {
    pub visible: bool,
    pub transform: Affine3A,
    pub v_max: f32,
    pub hit_point: Option<Vec3>,
    pub hit_normal: Option<Vec3>,
    pub hit_distance: f32,
}

impl Default for LaserVisual {
    fn default() -> Self {
        Self {
            visible: false,
            transform: Affine3A::IDENTITY,
            v_max: 0.0,
            hit_point: None,
            hit_normal: None,
            hit_distance: 0.0,
        }
    }
}
