use glam::{Affine3A, Quat, Vec2, Vec3};

use crate::desktop_bar::{DesktopBarState, alpha_to_opacity_percent};
use crate::settings::{SettingId, SettingsHitTarget};
use crate::types::{DesktopBarAction, Hand, MouseBtn, OverlayId, WindowId, WristButtonAction};

use super::grab_scale::GrabScaleState;

/// Per-window state for a single desktop overlay and its attached control bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesktopWindowState {
    pub id: WindowId,
    pub monitor_idx: usize,
    pub fps: u32,
    pub opacity: f32,
    pub locked: bool,
    pub pose: Affine3A,
    pub bar_pose: Affine3A,
    pub size: (f32, f32),
    pub custom_diagonal_meters: Option<f32>,
    pub pre_gather_pose: Option<Affine3A>,
    pub bar: DesktopBarState,
}

impl DesktopWindowState {
    /// Returns the window opacity rounded to the nearest integer percent (`10..=100`).
    #[must_use]
    pub fn opacity_percent(&self) -> u8 {
        alpha_to_opacity_percent(self.opacity)
    }
}

/// Active interaction state of the overlay state machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InteractionMode {
    Hidden,
    Idle,
    Hovering {
        hand: Hand,
        target: OverlayId,
        uv: Vec2,
    },
    ClickingOrDragging {
        hand: Hand,
        target: OverlayId,
        button: MouseBtn,
        press_screen_px: (i32, i32),
        raw_press_px: (i32, i32),
        press_abs: Option<(i32, i32)>,
        is_dragging: bool,
    },
    Grabbing {
        hand: Hand,
        target: OverlayId,
        local_dir: Vec3,
        local_rot: Quat,
        current_dist: f32,
        smoothed_pose: Affine3A,
        scale: Option<GrabScaleState>,
    },
    WristInteracting {
        hand: Hand,
        hovered_btn: Option<WristButtonAction>,
        pressed_btn: Option<WristButtonAction>,
    },
    BarInteracting {
        hand: Hand,
        window_id: WindowId,
        hovered: Option<DesktopBarAction>,
        pressed: Option<DesktopBarAction>,
        dragging_opacity: bool,
    },
    SettingsInteracting {
        hand: Hand,
        hovered: Option<SettingsHitTarget>,
        pressed: Option<SettingsHitTarget>,
        dragging_slider: Option<SettingId>,
    },
    MonitorRadial {
        hand: Hand,
        window_id: WindowId,
        press_start_ms: u64,
        radial_open: bool,
        selected: Option<u8>,
        radial_pose: Affine3A,
    },
}
