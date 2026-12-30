use glam::Vec2;

use crate::types::WristButtonAction;
use WristButtonAction::{
    AddWindow, ResetPose, ToggleBatteryDetail, ToggleDesktop, ToggleKeyboard, ToggleMediaPlayer,
    ToggleSettings,
};

pub const WRIST_TEX_WIDTH: u32 = 512;
pub const WRIST_TEX_HEIGHT: u32 = 424;
pub const WRIST_ASPECT_RATIO: f32 = 512.0 / 424.0;

pub const WRIST_UPPER_PLATE_RECT: (u32, u32, u32, u32) = (0, 0, 512, 300);
pub const WRIST_GAP_Y_RANGE: (u32, u32) = (300, 320);
pub const WRIST_DOCK_PLATE_RECT: (u32, u32, u32, u32) = (0, 320, 512, 104);
pub const WRIST_CLOCK_DIRTY_RECT: (u32, u32, u32, u32) = (16, 8, 480, 200);
pub const WRIST_HOME_BATTERY_HIT_RECT: (u32, u32, u32, u32) = (392, 232, 104, 56);
pub const WRIST_HOME_BATTERY_DIRTY_RECT: (u32, u32, u32, u32) = (388, 228, 112, 64);

/// Button region on the wrist watch UI in both pixels and normalized UV `[0, 1]^2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristButtonDef {
    pub action: WristButtonAction,
    pub label: &'static str,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

const fn btn_px(
    action: WristButtonAction,
    label: &'static str,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> WristButtonDef {
    WristButtonDef {
        action,
        label,
        x,
        y,
        width,
        height,
        u_min: x as f32 / WRIST_TEX_WIDTH as f32,
        v_min: y as f32 / WRIST_TEX_HEIGHT as f32,
        u_max: (x + width) as f32 / WRIST_TEX_WIDTH as f32,
        v_max: (y + height) as f32 / WRIST_TEX_HEIGHT as f32,
    }
}

pub const DOCK_BUTTONS: &[WristButtonDef] = &[
    btn_px(AddWindow, "+", 15, 332, 72, 80),
    btn_px(ToggleDesktop, "Desktop", 97, 332, 72, 80),
    btn_px(ToggleKeyboard, "Keyboard", 179, 332, 72, 80),
    btn_px(ResetPose, "Reset", 261, 332, 72, 80),
    btn_px(ToggleMediaPlayer, "Media", 343, 332, 72, 80),
    btn_px(ToggleSettings, "Settings", 425, 332, 72, 80),
];

pub const HOME_BUTTONS: &[WristButtonDef] = &[
    DOCK_BUTTONS[0],
    DOCK_BUTTONS[1],
    DOCK_BUTTONS[2],
    DOCK_BUTTONS[3],
    DOCK_BUTTONS[4],
    DOCK_BUTTONS[5],
    btn_px(ToggleBatteryDetail, "Battery", 392, 232, 104, 56),
];

#[must_use]
pub const fn button_px_rect(def: &WristButtonDef) -> (u32, u32, u32, u32) {
    (def.x, def.y, def.width, def.height)
}

#[must_use]
pub fn is_wrist_opaque_uv(uv: Vec2) -> bool {
    if !uv.x.is_finite()
        || !uv.y.is_finite()
        || !(0.0..=1.0).contains(&uv.x)
        || !(0.0..=1.0).contains(&uv.y)
    {
        return false;
    }
    let py = uv.y * WRIST_TEX_HEIGHT as f32;
    (0.0..=300.0).contains(&py) || (320.0..=424.0).contains(&py)
}

#[must_use]
pub fn hit_test_wrist(uv: Vec2) -> Option<WristButtonAction> {
    if !is_wrist_opaque_uv(uv) {
        return None;
    }
    HOME_BUTTONS
        .iter()
        .find(|d| uv.x >= d.u_min && uv.x <= d.u_max && uv.y >= d.v_min && uv.y <= d.v_max)
        .map(|d| d.action)
}
