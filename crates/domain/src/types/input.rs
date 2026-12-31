use glam::{Affine3A, Vec2, Vec3};

use crate::types::{Hand, MAX_TRACKED_DEVICES, MediaTickState, WristToast};

/// Low-frequency battery status for a tracked device.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DeviceBattery {
    pub present: bool,
    pub level: f32,
    pub is_charging: bool,
}

/// Per-frame snapshot of a single controller's pose and OpenVR input actions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControllerSample {
    pub valid: bool,
    pub pose: Affine3A,
    pub raw_pose: Option<Affine3A>,
    pub trigger_value: f32,
    pub right_click_mod: bool,
    pub grab_pressed: bool,
    pub actions_sampled: bool,
    pub stick: Vec2,
    pub toggle_overlay: bool,
    pub toggle_keyboard: bool,
    pub switch_monitor: bool,
    pub reset_overlay_pose: bool,
}

impl Default for ControllerSample {
    fn default() -> Self {
        Self {
            valid: false,
            pose: Affine3A::default(),
            raw_pose: None,
            trigger_value: 0.0,
            right_click_mod: false,
            grab_pressed: false,
            actions_sampled: true,
            stick: Vec2::ZERO,
            toggle_overlay: false,
            toggle_keyboard: false,
            switch_monitor: false,
            reset_overlay_pose: false,
        }
    }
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

/// OS keyboard lock indicator states polled at low cost (0-alloc).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct KeyboardLockStates {
    pub caps_lock: bool,
    pub num_lock: bool,
    pub scroll_lock: bool,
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
    pub incoming_toast: Option<WristToast>,
    pub removed_os_toast_id: Option<u32>,
    pub media: MediaTickState,
    pub keyboard_locks: KeyboardLockStates,
}

impl FrameInput {
    /// Returns the controller sample for `hand`.
    #[must_use]
    pub const fn controller(&self, hand: Hand) -> &ControllerSample {
        match hand {
            Hand::Left => &self.left,
            Hand::Right => &self.right,
        }
    }
}

/// Semantic haptic pulse category emitted on overlay interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HapticKind {
    HoverTick,
    KeyboardHoverTick,
    KeyPress,
    KeyRepeat,
    ButtonConfirm,
    Notification,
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
    ToggleActive,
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
