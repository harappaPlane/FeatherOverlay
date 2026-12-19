mod buttons;

pub use buttons::{LAUNCHER_BUTTONS, QUICK_SETTINGS_BUTTONS, WristButtonDef};

use glam::{Affine3A, EulerRot, Quat, Vec2, Vec3};

use crate::config::{AppConfig, WristConfig};
use crate::types::{
    DeviceBattery, Hand, KeyboardLayoutKind, MAX_TRACKED_DEVICES, WristButtonAction,
};

/// Aspect ratio (`width / height`) of the wrist watch UI overlay.
pub const WRIST_ASPECT_RATIO: f32 = 4.0 / 3.0;

/// Returns the active wrist button definitions for the current panel mode.
#[must_use]
pub const fn wrist_buttons(quick_settings_open: bool) -> &'static [WristButtonDef] {
    if quick_settings_open {
        QUICK_SETTINGS_BUTTONS
    } else {
        LAUNCHER_BUTTONS
    }
}

/// Hit-tests a normalized UV coordinate `[0, 1]^2` against the wrist UI buttons.
#[must_use]
pub fn hit_test_wrist_button(uv: Vec2, quick_settings_open: bool) -> Option<WristButtonAction> {
    if !uv.x.is_finite()
        || !uv.y.is_finite()
        || !(0.0..=1.0).contains(&uv.x)
        || !(0.0..=1.0).contains(&uv.y)
    {
        return None;
    }
    wrist_buttons(quick_settings_open)
        .iter()
        .find(|d| uv.x >= d.u_min && uv.x <= d.u_max && uv.y >= d.v_min && uv.y <= d.v_max)
        .map(|d| d.action)
}

/// Computes the controller-relative transform for the wrist watch overlay.
#[must_use]
pub fn wrist_relative_transform(cfg: &WristConfig) -> Affine3A {
    let rot = Quat::from_euler(
        EulerRot::YXZ,
        cfg.rotation_y_deg.to_radians(),
        cfg.rotation_x_deg.to_radians(),
        cfg.rotation_z_deg.to_radians(),
    );
    Affine3A::from_rotation_translation(rot, Vec3::new(cfg.offset_x, cfg.offset_y, cfg.offset_z))
}

/// Computes the world-space transform of the wrist watch overlay from the attached controller.
#[must_use]
pub fn wrist_world_transform(controller_pose: Affine3A, cfg: &WristConfig) -> Affine3A {
    controller_pose * wrist_relative_transform(cfg)
}

/// Computes `N_wrist . V_to_hmd` between wrist normal (`+Z`) and unit direction toward the HMD.
#[must_use]
pub fn wrist_gaze_dot(wrist_world: Affine3A, hmd_pos: Vec3) -> f32 {
    let normal = wrist_world.transform_vector3(Vec3::Z).normalize_or_zero();
    let to_hmd = (hmd_pos - Vec3::from(wrist_world.translation)).normalize_or_zero();
    normal.dot(to_hmd)
}

/// Evaluates wrist watch visibility using gaze angle hysteresis (`show_angle_deg` / `hide_angle_deg`).
#[must_use]
pub fn update_wrist_visibility(
    currently_visible: bool,
    wrist_world: Affine3A,
    hmd_pos: Vec3,
    cfg: &WristConfig,
) -> bool {
    if !cfg.enabled || !wrist_world.is_finite() || !hmd_pos.is_finite() {
        return false;
    }
    let dot = wrist_gaze_dot(wrist_world, hmd_pos);
    if !dot.is_finite() {
        return false;
    }
    let deg = if currently_visible {
        cfg.hide_angle_deg
    } else {
        cfg.show_angle_deg
    };
    dot >= deg.to_radians().cos() - 1e-6
}

/// Applies a quick-settings button action directly to `cfg`. Returns `true` if `cfg` changed.
pub fn apply_quick_setting(action: WristButtonAction, cfg: &mut AppConfig) -> bool {
    match action {
        WristButtonAction::CycleCaptureFps => {
            cfg.performance.capture_fps = match cfg.performance.capture_fps {
                30 => 60,
                60 => 90,
                _ => 30,
            };
            true
        }
        WristButtonAction::AdjustDiagonal(delta) => {
            let next = ((cfg.display.diagonal_meters + delta as f32 * 0.1) * 100.0).round() / 100.0;
            let clamped = next.clamp(0.3, 5.0);
            let changed = (clamped - cfg.display.diagonal_meters).abs() > 1e-5;
            cfg.display.diagonal_meters = clamped;
            changed
        }
        WristButtonAction::AdjustOpacity(delta) => {
            let next = ((cfg.display.opacity + delta as f32 * 0.1) * 100.0).round() / 100.0;
            let clamped = next.clamp(0.1, 1.0);
            let changed = (clamped - cfg.display.opacity).abs() > 1e-5;
            cfg.display.opacity = clamped;
            changed
        }
        WristButtonAction::ToggleWristHand => {
            cfg.wrist.hand = cfg.wrist.hand.other();
            true
        }
        WristButtonAction::ToggleKeyboardLayout => {
            cfg.keyboard.layout = match cfg.keyboard.layout {
                KeyboardLayoutKind::Jis => KeyboardLayoutKind::Us,
                KeyboardLayoutKind::Us => KeyboardLayoutKind::Jis,
            };
            true
        }
        _ => false,
    }
}

/// Normalizes a [`DeviceBattery`] sample into `(present, percent_0_to_100, is_charging)`
/// so `NaN`/non-finite values map to `0%` and sub-1% noise does not trigger redraws.
#[must_use]
pub fn normalize_battery(b: DeviceBattery) -> (bool, u8, bool) {
    let pct = if b.level.is_finite() {
        (b.level.clamp(0.0, 1.0) * 100.0).round() as u8
    } else {
        0
    };
    (b.present, pct, b.is_charging)
}

/// Returns `true` when any tracked device's normalized battery display status changed.
#[must_use]
pub fn batteries_changed(
    prev: &[DeviceBattery; MAX_TRACKED_DEVICES],
    curr: &[DeviceBattery; MAX_TRACKED_DEVICES],
) -> bool {
    prev.iter()
        .zip(curr.iter())
        .any(|(&a, &b)| normalize_battery(a) != normalize_battery(b))
}

/// Stateful tracker for wrist watch visibility, diff redraws, and quick-settings panel.
#[derive(Debug, Clone, PartialEq)]
pub struct WristState {
    pub visible: bool,
    pub pending_show: bool,
    pub quick_settings_open: bool,
    pub hovered_btn: Option<WristButtonAction>,
    pub pressed_btn: Option<WristButtonAction>,
    pub last_clock_sec: Option<u64>,
    pub last_batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub last_hand: Option<Hand>,
    pub last_rel_transform: Option<Affine3A>,
    pub last_width_meters: Option<f32>,
    pub dirty: bool,
}

impl Default for WristState {
    fn default() -> Self {
        Self {
            visible: false,
            pending_show: false,
            quick_settings_open: false,
            hovered_btn: None,
            pressed_btn: None,
            last_clock_sec: None,
            last_batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
            last_hand: None,
            last_rel_transform: None,
            last_width_meters: None,
            dirty: true,
        }
    }
}
