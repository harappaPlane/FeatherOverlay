use glam::{Affine3A, Vec2, Vec3};

use crate::types::{DesktopBarAction, MAX_MONITORS};

/// Aspect ratio (`width / height`) of the `384 x 256` desktop control bar texture.
pub const DESKTOP_BAR_ASPECT_RATIO: f32 = 384.0 / 256.0;

/// Physical width of the desktop control bar overlay in meters.
pub const DESKTOP_BAR_WIDTH_METERS: f32 = 0.36;

/// Lock button rectangle in normalized UV `(u_min, v_min, u_max, v_max)`.
pub const LOCK_BUTTON_RECT: (f32, f32, f32, f32) = (0.02, 0.04, 0.18, 0.28);

/// Monitor picker button rectangle in normalized UV `(u_min, v_min, u_max, v_max)`.
pub const MONITOR_BUTTON_RECT: (f32, f32, f32, f32) = (0.20, 0.04, 0.36, 0.28);

/// Left edge of the monitor selector dropdown.
pub const PICKER_U_MIN: f32 = 0.40;

/// Right edge of the monitor selector dropdown.
pub const PICKER_U_MAX: f32 = 0.98;

/// Top edge of the first monitor selector row.
pub const PICKER_V_START: f32 = 0.04;

/// Vertical distance between consecutive monitor selector rows.
pub const PICKER_ROW_STRIDE: f32 = 0.115;

/// Height of each monitor selector row.
pub const PICKER_ROW_HEIGHT: f32 = 0.105;

/// Returns the normalized UV bounds `(u_min, v_min, u_max, v_max)` of picker row `idx`.
#[must_use]
pub fn picker_row_rect(idx: usize) -> Option<(f32, f32, f32, f32)> {
    if idx >= MAX_MONITORS {
        return None;
    }
    let v_min = PICKER_V_START + idx as f32 * PICKER_ROW_STRIDE;
    Some((PICKER_U_MIN, v_min, PICKER_U_MAX, v_min + PICKER_ROW_HEIGHT))
}

/// Computes the desktop-bar world pose relative to the desktop overlay pose and height.
#[must_use]
pub fn desktop_bar_relative_pose(desktop_pose: Affine3A, desktop_height_m: f32) -> Affine3A {
    let h = if desktop_height_m.is_finite() && desktop_height_m > 0.0 {
        desktop_height_m
    } else {
        0.7
    };
    let local_x = (0.50 - 0.19) * DESKTOP_BAR_WIDTH_METERS;
    let bar_h = DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_ASPECT_RATIO;
    let local_y = -(h * 0.5) - 0.025 - (0.50 - 0.04) * bar_h;
    let local_z = 0.005;
    let offset = Vec3::new(local_x, local_y, local_z);
    if !desktop_pose.is_finite() {
        return Affine3A::from_translation(offset);
    }
    desktop_pose * Affine3A::from_translation(offset)
}

fn uv_in_rect(uv: Vec2, rect: (f32, f32, f32, f32)) -> bool {
    let (u_min, v_min, u_max, v_max) = rect;
    uv.x >= u_min && uv.x <= u_max && uv.y >= v_min && uv.y <= v_max
}

/// Hit-tests a normalized UV coordinate against the desktop control bar elements.
#[must_use]
pub fn hit_test_desktop_bar(
    uv: Vec2,
    locked: bool,
    picker_open: bool,
    monitor_count: usize,
) -> Option<DesktopBarAction> {
    if !uv.x.is_finite()
        || !uv.y.is_finite()
        || !(0.0..=1.0).contains(&uv.x)
        || !(0.0..=1.0).contains(&uv.y)
    {
        return None;
    }
    if uv_in_rect(uv, LOCK_BUTTON_RECT) {
        return Some(DesktopBarAction::ToggleLock);
    }
    if locked {
        return None;
    }
    if uv_in_rect(uv, MONITOR_BUTTON_RECT) {
        return Some(DesktopBarAction::ToggleMonitorPicker);
    }
    if picker_open {
        let rows = monitor_count.min(MAX_MONITORS);
        for idx in 0..rows {
            if picker_row_rect(idx).is_some_and(|rect| uv_in_rect(uv, rect)) {
                return Some(DesktopBarAction::SelectMonitor(idx));
            }
        }
    }
    None
}

/// Transient interaction and visual state of the desktop control bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopBarState {
    pub locked: bool,
    pub picker_open: bool,
    pub hovered: Option<DesktopBarAction>,
    pub pressed: Option<DesktopBarAction>,
    pub dirty: bool,
}

impl Default for DesktopBarState {
    fn default() -> Self {
        Self {
            locked: false,
            picker_open: false,
            hovered: None,
            pressed: None,
            dirty: true,
        }
    }
}
