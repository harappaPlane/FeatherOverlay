mod input;
mod ui;

pub use input::*;
pub use ui::*;

use serde::{Deserialize, Serialize};

/// Logical desktop window slot identifier (`0..MAX_DESKTOP_WINDOWS`).
pub type WindowId = u8;

/// Maximum number of simultaneous desktop overlay windows (fixed-size, zero-alloc).
pub const MAX_DESKTOP_WINDOWS: usize = 8;

/// Maximum number of monitors tracked in a single virtual desktop layout.
pub const MAX_MONITORS: usize = 8;

/// Maximum number of tracked OpenVR devices reported in `FrameInput`.
pub const MAX_TRACKED_DEVICES: usize = 16;

/// Pre-allocated capacity for the per-tick command buffer (supports 8-window batch ops).
pub const INITIAL_COMMAND_CAPACITY: usize = 224;

/// Maximum length of the laser pointer ray and fixed rigid quad (meters).
pub const MAX_RAY_LENGTH: f32 = 4.0;

/// Visual thickness of the laser beam quad (meters).
pub const LASER_WIDTH_METERS: f32 = 0.004;

/// Default placement distance in front of the HMD (meters).
pub const DEFAULT_OVERLAY_DISTANCE: f32 = 1.5;

/// Logical overlay identifier within the Phase 1 MVP system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayId {
    Desktop(WindowId),
    DesktopBar(WindowId),
    Keyboard,
    Wrist,
    WristMedia,
    WristBattery,
    WristToast,
    Settings,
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

    /// Returns `0` for `Left` and `1` for `Right`.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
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
