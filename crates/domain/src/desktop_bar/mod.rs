mod hit_test;
mod layout;
mod layout_actions;
mod radial;

pub use hit_test::{hit_test_desktop_bar, is_desktop_bar_opaque_uv};
pub use layout::{
    BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_POPOVER_CARD_PX, BAR_SETTINGS_BUTTON_PX,
    BAR_UPPER_HEIGHT_PX, BAR_UPPER_PLATE_PX, BAR4_DELETE_BUTTON_PX, BAR4_LOCK_BUTTON_PX,
    BAR4_MONITOR_BUTTON_PX, BAR4_SETTINGS_BUTTON_PX, BAR4_UPPER_PLATE_PX, DESKTOP_BAR_ASPECT_RATIO,
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, OPACITY_SLIDER_HIT_PX,
    OPACITY_SLIDER_TRACK_PX, alpha_to_opacity_percent, desktop_bar_relative_pose, fps_chip_px_rect,
    opacity_percent_from_uv, opacity_percent_to_alpha, px_rect_to_uv, quantize_opacity_percent,
};
pub use layout_actions::{bar_button_px_rect, bar_button_px_rect_for, upper_plate_px_rect};
pub use radial::{
    RADIAL_ANGLE_HYSTERESIS_RAD, RADIAL_CENTER_PX, RADIAL_DEADZONE_DEFAULT_PX,
    RADIAL_DEADZONE_HYSTERESIS_PX, RADIAL_DIRTY_RECT_PX, RADIAL_OUTER_RADIUS_PX,
    RADIAL_SHORT_PRESS_MARGIN_PX, RADIAL_Z_OFFSET_M, radial_overlay_pose, radial_sector_angles,
    radial_select_sector,
};

use crate::types::DesktopBarAction;

/// Transient hover/press and dirty state for a single window's desktop control bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopBarState {
    pub hovered: Option<DesktopBarAction>,
    pub pressed: Option<DesktopBarAction>,
    pub dirty: bool,
}

impl Default for DesktopBarState {
    fn default() -> Self {
        Self {
            hovered: None,
            pressed: None,
            dirty: true,
        }
    }
}
