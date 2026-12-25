use glam::Vec2;

use crate::types::{WristButtonAction, WristView};
use WristButtonAction::{
    AddWindow, AdjustDiagonal, CycleKeyboardSize, CycleTheme, ResetPose, ToggleBatteryDetail,
    ToggleBlockVrInput, ToggleDesktop, ToggleKeyboard, ToggleKeyboardLayout, ToggleLanguage,
    ToggleQuickSettings, ToggleReduceTransparency, ToggleWristHand,
};

pub const WRIST_TEX_WIDTH: u32 = 512;
pub const WRIST_TEX_HEIGHT: u32 = 620;
pub const WRIST_ASPECT_RATIO: f32 = WRIST_TEX_WIDTH as f32 / WRIST_TEX_HEIGHT as f32;

pub const WRIST_TOAST_RECT: (u32, u32, u32, u32) = (0, 0, 512, 68);
pub const WRIST_UPPER_PLATE_RECT: (u32, u32, u32, u32) = (0, 76, 512, 300);
pub const WRIST_GAP_Y_RANGE: (u32, u32) = (376, 396);
pub const WRIST_DOCK_PLATE_RECT: (u32, u32, u32, u32) = (0, 396, 512, 104);
pub const WRIST_EXPANDED_PLATE_RECT: (u32, u32, u32, u32) = (0, 76, 512, 528);
pub const WRIST_CLOCK_DIRTY_RECT: (u32, u32, u32, u32) = (16, 84, 480, 200);
pub const WRIST_HOME_BATTERY_HIT_RECT: (u32, u32, u32, u32) = (408, 304, 88, 60);
pub const WRIST_HOME_BATTERY_DIRTY_RECT: (u32, u32, u32, u32) = (404, 300, 96, 64);
pub const BATTERY_DETAIL_BACK_RECT: (u32, u32, u32, u32) = (16, 84, 140, 60);
pub const BATTERY_DETAIL_ROW_Y_START: u32 = 152;
pub const BATTERY_DETAIL_ROW_STRIDE: u32 = 54;
pub const BATTERY_DETAIL_ROW_HEIGHT: u32 = 48;
pub const QUICK_SETTINGS_ROW_COUNT: usize = 7;
pub const QUICK_SETTINGS_ROW_Y_START: u32 = 154;
pub const QUICK_SETTINGS_ROW_STRIDE: u32 = 62;
pub const QUICK_SETTINGS_ROW_HEIGHT: u32 = 52;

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
    btn_px(AddWindow, "+", 26, 408, 80, 80),
    btn_px(ToggleDesktop, "Desktop", 121, 408, 80, 80),
    btn_px(ToggleKeyboard, "Keyboard", 216, 408, 80, 80),
    btn_px(ResetPose, "Reset", 311, 408, 80, 80),
    btn_px(ToggleQuickSettings, "Settings", 406, 408, 80, 80),
];

pub const HOME_BUTTONS: &[WristButtonDef] = &[
    DOCK_BUTTONS[0],
    DOCK_BUTTONS[1],
    DOCK_BUTTONS[2],
    DOCK_BUTTONS[3],
    DOCK_BUTTONS[4],
    btn_px(ToggleBatteryDetail, "Battery", 408, 304, 88, 60),
];

pub const BATTERY_DETAIL_BUTTONS: &[WristButtonDef] =
    &[btn_px(ToggleBatteryDetail, "Back", 0, 76, 512, 528)];

pub const QUICK_SETTINGS_BUTTONS: &[WristButtonDef] = &[
    btn_px(ToggleQuickSettings, "戻る", 16, 86, 140, 60),
    btn_px(CycleTheme, "テーマ", 240, 154, 252, 52),
    btn_px(
        ToggleReduceTransparency,
        "透明度を下げる",
        340,
        216,
        152,
        52,
    ),
    btn_px(AdjustDiagonal(-1), "-", 240, 278, 72, 52),
    btn_px(AdjustDiagonal(1), "+", 420, 278, 72, 52),
    btn_px(ToggleKeyboardLayout, "JIS/US", 240, 340, 116, 52),
    btn_px(CycleKeyboardSize, "サイズ", 368, 340, 124, 52),
    btn_px(ToggleWristHand, "装着腕", 340, 402, 152, 52),
    btn_px(ToggleBlockVrInput, "VR入力ブロック", 340, 464, 152, 52),
    btn_px(ToggleLanguage, "言語", 340, 526, 152, 52),
];

#[must_use]
pub const fn wrist_buttons_for_view(view: WristView) -> &'static [WristButtonDef] {
    match view {
        WristView::Home => HOME_BUTTONS,
        WristView::BatteryDetail => BATTERY_DETAIL_BUTTONS,
        WristView::QuickSettings => QUICK_SETTINGS_BUTTONS,
    }
}

#[must_use]
pub const fn button_px_rect(def: &WristButtonDef) -> (u32, u32, u32, u32) {
    (def.x, def.y, def.width, def.height)
}

#[must_use]
pub const fn battery_detail_row_rect(slot: usize) -> Option<(u32, u32, u32, u32)> {
    if slot < 8 {
        Some((
            16,
            BATTERY_DETAIL_ROW_Y_START + slot as u32 * BATTERY_DETAIL_ROW_STRIDE,
            480,
            52,
        ))
    } else {
        None
    }
}

#[must_use]
pub fn is_wrist_opaque_uv(uv: Vec2, view: WristView) -> bool {
    if !uv.x.is_finite()
        || !uv.y.is_finite()
        || !(0.0..=1.0).contains(&uv.x)
        || !(0.0..=1.0).contains(&uv.y)
    {
        return false;
    }
    let py = uv.y * WRIST_TEX_HEIGHT as f32;
    match view {
        WristView::Home => (76.0..=376.0).contains(&py) || (396.0..=500.0).contains(&py),
        WristView::BatteryDetail | WristView::QuickSettings => (76.0..=604.0).contains(&py),
    }
}

#[must_use]
pub fn hit_test_wrist(uv: Vec2, view: WristView) -> Option<WristButtonAction> {
    if !is_wrist_opaque_uv(uv, view) {
        return None;
    }
    wrist_buttons_for_view(view)
        .iter()
        .find(|d| uv.x >= d.u_min && uv.x <= d.u_max && uv.y >= d.v_min && uv.y <= d.v_max)
        .map(|d| d.action)
}
