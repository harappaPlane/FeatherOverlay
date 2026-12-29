use glam::Vec2;

use crate::types::{DESKTOP_FPS_PRESETS, DesktopBarAction};

use super::layout::{
    BAR_POPOVER_CARD_PX, BAR_UPPER_HEIGHT_PX, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH,
    OPACITY_SLIDER_HIT_PX, fps_chip_px_rect, opacity_percent_from_uv,
};
use super::layout_actions::{bar_button_px_rect_for, upper_plate_px_rect};

fn px_in_rect(px: f32, py: f32, (x, y, w, h): (u32, u32, u32, u32)) -> bool {
    let x0 = x as f32;
    let y0 = y as f32;
    px >= x0 && px <= x0 + w as f32 && py >= y0 && py <= y0 + h as f32
}

fn uv_to_px(uv: Vec2) -> Option<(f32, f32)> {
    if !uv.x.is_finite()
        || !uv.y.is_finite()
        || !(0.0..=1.0).contains(&uv.x)
        || !(0.0..=1.0).contains(&uv.y)
    {
        return None;
    }
    Some((
        uv.x * DESKTOP_BAR_TEX_WIDTH as f32,
        uv.y * DESKTOP_BAR_TEX_HEIGHT as f32,
    ))
}

/// Returns `true` when `uv` falls inside a visible (non-transparent) plate of the desktop bar.
#[must_use]
pub fn is_desktop_bar_opaque_uv(uv: Vec2, settings_open: bool, monitor_count: usize) -> bool {
    let Some((px, py)) = uv_to_px(uv) else {
        return false;
    };
    if px_in_rect(px, py, upper_plate_px_rect(monitor_count)) {
        return true;
    }
    settings_open && px_in_rect(px, py, BAR_POPOVER_CARD_PX)
}

/// Hit-tests a normalized UV coordinate against the `640 x 480` desktop control bar.
///
/// - When `locked == true`, `ToggleLock` and `DeleteWindow` remain active while
///   `MonitorSwitch`, `ToggleSettings`, and the entire popover area return `None`.
/// - When `settings_open == false`, everything below `y = 96` is transparent and returns `None`.
#[must_use]
pub fn hit_test_desktop_bar(
    uv: Vec2,
    locked: bool,
    settings_open: bool,
    monitor_count: usize,
) -> Option<DesktopBarAction> {
    let (px, py) = uv_to_px(uv)?;

    if bar_button_px_rect_for(DesktopBarAction::ToggleLock, monitor_count)
        .is_some_and(|r| px_in_rect(px, py, r))
    {
        return Some(DesktopBarAction::ToggleLock);
    }
    if bar_button_px_rect_for(DesktopBarAction::DeleteWindow, monitor_count)
        .is_some_and(|r| px_in_rect(px, py, r))
    {
        return Some(DesktopBarAction::DeleteWindow);
    }
    if locked {
        return None;
    }
    if monitor_count >= 2
        && bar_button_px_rect_for(DesktopBarAction::MonitorSwitch, monitor_count)
            .is_some_and(|r| px_in_rect(px, py, r))
    {
        return Some(DesktopBarAction::MonitorSwitch);
    }
    if bar_button_px_rect_for(DesktopBarAction::ToggleSettings, monitor_count)
        .is_some_and(|r| px_in_rect(px, py, r))
    {
        return Some(DesktopBarAction::ToggleSettings);
    }
    if !settings_open || py < BAR_UPPER_HEIGHT_PX as f32 {
        return None;
    }

    for (idx, &fps) in DESKTOP_FPS_PRESETS.iter().enumerate() {
        if fps_chip_px_rect(idx).is_some_and(|r| px_in_rect(px, py, r)) {
            return Some(DesktopBarAction::SetFps(fps));
        }
    }
    if px_in_rect(px, py, OPACITY_SLIDER_HIT_PX) {
        return Some(DesktopBarAction::SetOpacityPercent(
            opacity_percent_from_uv(uv),
        ));
    }
    None
}
