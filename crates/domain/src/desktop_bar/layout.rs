use glam::{Affine3A, Vec2, Vec3};

use crate::types::{
    DESKTOP_FPS_PRESETS, DesktopBarAction, MAX_MONITORS, MAX_OPACITY_PERCENT, MIN_OPACITY_PERCENT,
    OPACITY_STEP_PERCENT,
};

/// Fixed desktop control bar texture width in pixels (upper bar + popover canvas).
pub const DESKTOP_BAR_TEX_WIDTH: u32 = 640;

/// Fixed desktop control bar texture height in pixels (`0..96` bar, `96..480` popover).
pub const DESKTOP_BAR_TEX_HEIGHT: u32 = 480;

/// Aspect ratio (`width / height`) of the fixed `640 x 480` desktop control bar texture.
pub const DESKTOP_BAR_ASPECT_RATIO: f32 =
    DESKTOP_BAR_TEX_WIDTH as f32 / DESKTOP_BAR_TEX_HEIGHT as f32;

/// Physical width of the desktop control bar overlay in meters.
pub const DESKTOP_BAR_WIDTH_METERS: f32 = 0.42;

/// Vertical boundary separating the always-visible upper bar (`0..96`) and popover (`96..480`).
pub const BAR_UPPER_HEIGHT_PX: u32 = 96;

/// Upper floating bar glass plate `(x, y, width, height)` in pixels, horizontally centered.
pub const BAR_UPPER_PLATE_PX: (u32, u32, u32, u32) = (176, 8, 288, 80);

/// Popover settings card `(x, y, width, height)` in pixels (visible only when settings are open).
pub const BAR_POPOVER_CARD_PX: (u32, u32, u32, u32) = (16, 104, 608, 368);

/// Lock toggle button pixel rect `(x, y, width, height)` (>= 60pt target).
pub const BAR_LOCK_BUTTON_PX: (u32, u32, u32, u32) = (188, 12, 80, 72);

/// Window settings popover toggle button pixel rect `(x, y, width, height)` (>= 60pt target).
pub const BAR_SETTINGS_BUTTON_PX: (u32, u32, u32, u32) = (280, 12, 80, 72);

/// Window delete button pixel rect `(x, y, width, height)` (>= 60pt target).
pub const BAR_DELETE_BUTTON_PX: (u32, u32, u32, u32) = (372, 12, 80, 72);

/// Opacity slider visual track `(x, y, width, height)` in pixels (`10%..=100%`).
pub const OPACITY_SLIDER_TRACK_PX: (u32, u32, u32, u32) = (44, 428, 552, 12);

/// Opacity slider interactive hit box `(x, y, width, height)` in pixels (>= 60pt height).
pub const OPACITY_SLIDER_HIT_PX: (u32, u32, u32, u32) = (32, 404, 576, 60);

const MONITOR_CHIP_COLS: usize = 4;
const MONITOR_CHIP_X_START: u32 = 32;
const MONITOR_CHIP_Y_START: u32 = 144;
const MONITOR_CHIP_W: u32 = 135;
const MONITOR_CHIP_H: u32 = 60;
const MONITOR_CHIP_GAP_X: u32 = 12;
const MONITOR_CHIP_GAP_Y: u32 = 8;

const FPS_CHIP_X_START: u32 = 32;
const FPS_CHIP_Y: u32 = 312;
const FPS_CHIP_W: u32 = 184;
const FPS_CHIP_H: u32 = 60;
const FPS_CHIP_GAP_X: u32 = 12;

/// Returns the pixel rect `(x, y, width, height)` for monitor chip `idx` (`0..MAX_MONITORS`).
#[must_use]
pub const fn monitor_chip_px_rect(idx: usize) -> Option<(u32, u32, u32, u32)> {
    if idx >= MAX_MONITORS {
        return None;
    }
    let col = (idx % MONITOR_CHIP_COLS) as u32;
    let row = (idx / MONITOR_CHIP_COLS) as u32;
    let x = MONITOR_CHIP_X_START + col * (MONITOR_CHIP_W + MONITOR_CHIP_GAP_X);
    let y = MONITOR_CHIP_Y_START + row * (MONITOR_CHIP_H + MONITOR_CHIP_GAP_Y);
    Some((x, y, MONITOR_CHIP_W, MONITOR_CHIP_H))
}

/// Returns the pixel rect `(x, y, width, height)` for FPS preset chip `idx` (`0..3`).
#[must_use]
pub const fn fps_chip_px_rect(idx: usize) -> Option<(u32, u32, u32, u32)> {
    if idx >= DESKTOP_FPS_PRESETS.len() {
        return None;
    }
    let x = FPS_CHIP_X_START + idx as u32 * (FPS_CHIP_W + FPS_CHIP_GAP_X);
    Some((x, FPS_CHIP_Y, FPS_CHIP_W, FPS_CHIP_H))
}

/// Returns the pixel rect `(x, y, width, height)` for any [`DesktopBarAction`].
#[must_use]
pub const fn bar_button_px_rect(action: DesktopBarAction) -> Option<(u32, u32, u32, u32)> {
    match action {
        DesktopBarAction::ToggleLock => Some(BAR_LOCK_BUTTON_PX),
        DesktopBarAction::ToggleSettings => Some(BAR_SETTINGS_BUTTON_PX),
        DesktopBarAction::DeleteWindow => Some(BAR_DELETE_BUTTON_PX),
        DesktopBarAction::SelectMonitor(idx) => monitor_chip_px_rect(idx),
        DesktopBarAction::SetFps(30) => fps_chip_px_rect(0),
        DesktopBarAction::SetFps(60) => fps_chip_px_rect(1),
        DesktopBarAction::SetFps(90) => fps_chip_px_rect(2),
        DesktopBarAction::SetFps(_) => None,
        DesktopBarAction::SetOpacityPercent(_) => Some(OPACITY_SLIDER_HIT_PX),
    }
}

/// Converts a `(x, y, width, height)` pixel rect to normalized UV `(u_min, v_min, u_max, v_max)`.
#[must_use]
pub fn px_rect_to_uv((x, y, w, h): (u32, u32, u32, u32)) -> (f32, f32, f32, f32) {
    let tw = DESKTOP_BAR_TEX_WIDTH as f32;
    let th = DESKTOP_BAR_TEX_HEIGHT as f32;
    (
        x as f32 / tw,
        y as f32 / th,
        (x + w) as f32 / tw,
        (y + h) as f32 / th,
    )
}

/// Clamps `raw_percent` to `MIN_OPACITY_PERCENT..=MAX_OPACITY_PERCENT` and snaps to
/// the nearest `step`-percent increment anchored at `MIN_OPACITY_PERCENT`.
#[must_use]
pub const fn quantize_opacity_percent(raw_percent: u8, step: u8) -> u8 {
    let clamped = if raw_percent < MIN_OPACITY_PERCENT {
        MIN_OPACITY_PERCENT
    } else if raw_percent > MAX_OPACITY_PERCENT {
        MAX_OPACITY_PERCENT
    } else {
        raw_percent
    };
    if step <= 1 {
        return clamped;
    }
    let offset = clamped - MIN_OPACITY_PERCENT;
    let snapped_offset = ((offset as u16 + (step as u16) / 2) / (step as u16)) * (step as u16);
    let snapped = MIN_OPACITY_PERCENT as u16 + snapped_offset;
    if snapped > MAX_OPACITY_PERCENT as u16 {
        MAX_OPACITY_PERCENT
    } else {
        snapped as u8
    }
}

/// Maps a bar UV coordinate to a clamped integer opacity percentage (`10..=100`, 1% steps).
#[must_use]
pub fn opacity_percent_from_uv(uv: Vec2) -> u8 {
    if !uv.x.is_finite() {
        return MAX_OPACITY_PERCENT;
    }
    let (track_x, _, track_w, _) = OPACITY_SLIDER_TRACK_PX;
    let px_x = uv.x * DESKTOP_BAR_TEX_WIDTH as f32;
    let t = ((px_x - track_x as f32) / track_w as f32).clamp(0.0, 1.0);
    let span = (MAX_OPACITY_PERCENT - MIN_OPACITY_PERCENT) as f32;
    let pct = (MIN_OPACITY_PERCENT as f32 + t * span).round() as u8;
    quantize_opacity_percent(pct, OPACITY_STEP_PERCENT)
}

/// Converts an integer opacity percentage (`10..=100`) to normalized alpha (`0.10..=1.00`).
#[must_use]
pub const fn opacity_percent_to_alpha(percent: u8) -> f32 {
    let clamped = if percent < MIN_OPACITY_PERCENT {
        MIN_OPACITY_PERCENT
    } else if percent > MAX_OPACITY_PERCENT {
        MAX_OPACITY_PERCENT
    } else {
        percent
    };
    clamped as f32 / 100.0
}

/// Converts normalized alpha (`0.10..=1.00`) to the nearest integer opacity percentage (`10..=100`).
#[must_use]
pub fn alpha_to_opacity_percent(alpha: f32) -> u8 {
    if !alpha.is_finite() {
        return MAX_OPACITY_PERCENT;
    }
    let pct = (alpha * 100.0).round();
    pct.clamp(MIN_OPACITY_PERCENT as f32, MAX_OPACITY_PERCENT as f32) as u8
}

/// Computes the desktop-bar world pose so the upper bar center sits directly below
/// the desktop overlay's bottom-center edge.
#[must_use]
pub fn desktop_bar_relative_pose(desktop_pose: Affine3A, desktop_height_m: f32) -> Affine3A {
    let h = if desktop_height_m.is_finite() && desktop_height_m > 0.0 {
        desktop_height_m
    } else {
        0.7
    };
    let bar_h = DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_ASPECT_RATIO;
    let upper_top_v = BAR_UPPER_PLATE_PX.1 as f32 / DESKTOP_BAR_TEX_HEIGHT as f32;
    let gap_m = 0.020;
    let local_y = -(h * 0.5) - gap_m - (0.5 - upper_top_v) * bar_h;
    let offset = Vec3::new(0.0, local_y, 0.005);
    if !desktop_pose.is_finite() {
        return Affine3A::from_translation(offset);
    }
    desktop_pose * Affine3A::from_translation(offset)
}
