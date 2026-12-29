use crate::types::DesktopBarAction;

use super::layout::{
    BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_SETTINGS_BUTTON_PX, BAR_UPPER_PLATE_PX,
    BAR4_DELETE_BUTTON_PX, BAR4_LOCK_BUTTON_PX, BAR4_MONITOR_BUTTON_PX, BAR4_SETTINGS_BUTTON_PX,
    BAR4_UPPER_PLATE_PX, OPACITY_SLIDER_HIT_PX, fps_chip_px_rect,
};

/// Returns the upper bar plate pixel rect for the active monitor count.
#[must_use]
pub const fn upper_plate_px_rect(monitor_count: usize) -> (u32, u32, u32, u32) {
    if monitor_count >= 2 {
        BAR4_UPPER_PLATE_PX
    } else {
        BAR_UPPER_PLATE_PX
    }
}

/// Returns the pixel rect `(x, y, width, height)` for `action` under `monitor_count`.
#[must_use]
pub const fn bar_button_px_rect_for(
    action: DesktopBarAction,
    monitor_count: usize,
) -> Option<(u32, u32, u32, u32)> {
    if monitor_count >= 2 {
        match action {
            DesktopBarAction::ToggleLock => return Some(BAR4_LOCK_BUTTON_PX),
            DesktopBarAction::MonitorSwitch => return Some(BAR4_MONITOR_BUTTON_PX),
            DesktopBarAction::ToggleSettings => return Some(BAR4_SETTINGS_BUTTON_PX),
            DesktopBarAction::DeleteWindow => return Some(BAR4_DELETE_BUTTON_PX),
            _ => {}
        }
    }
    match action {
        DesktopBarAction::ToggleLock => Some(BAR_LOCK_BUTTON_PX),
        DesktopBarAction::MonitorSwitch => None,
        DesktopBarAction::ToggleSettings => Some(BAR_SETTINGS_BUTTON_PX),
        DesktopBarAction::DeleteWindow => Some(BAR_DELETE_BUTTON_PX),
        DesktopBarAction::SetFps(30) => fps_chip_px_rect(0),
        DesktopBarAction::SetFps(60) => fps_chip_px_rect(1),
        DesktopBarAction::SetFps(90) => fps_chip_px_rect(2),
        DesktopBarAction::SetFps(_) => None,
        DesktopBarAction::SetOpacityPercent(_) => Some(OPACITY_SLIDER_HIT_PX),
    }
}

/// Returns the pixel rect `(x, y, width, height)` for `action` in the single-monitor layout.
#[must_use]
pub const fn bar_button_px_rect(action: DesktopBarAction) -> Option<(u32, u32, u32, u32)> {
    bar_button_px_rect_for(action, 1)
}
