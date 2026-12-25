use domain::{
    DOCK_BUTTONS, DeviceBattery, MAX_TRACKED_DEVICES, QUICK_SETTINGS_ROW_COUNT, ThemePalette,
    WRIST_CLOCK_DIRTY_RECT, WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_TOAST_RECT, WristButtonAction,
    WristView, battery_detail_row_rect, button_px_rect,
};

use crate::{DirtyRect, FontCache, GlassSurface};

use super::text;
use super::{WristRenderSnapshot, home, views};

fn hover_press_changed(
    prev: &WristRenderSnapshot,
    cur: &WristRenderSnapshot,
    action: WristButtonAction,
) -> bool {
    (prev.hovered == Some(action)) != (cur.hovered == Some(action))
        || (prev.pressed == Some(action)) != (cur.pressed == Some(action))
}

pub(super) fn apply_partial(
    surface: &mut GlassSurface,
    prev: &WristRenderSnapshot,
    cur: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> DirtyRect {
    let mut dirty = DirtyRect::default();
    if prev.active_toast != cur.active_toast {
        let r = DirtyRect::from_tuple(WRIST_TOAST_RECT);
        surface.restore_rect_from_base(r);
        home::draw_toast(surface, cur, palette, fonts);
        dirty = dirty.union(r);
    }
    match cur.view {
        WristView::Home => apply_home(surface, prev, cur, palette, fonts, dirty),
        WristView::BatteryDetail => apply_detail(surface, prev, cur, palette, fonts, dirty),
        WristView::QuickSettings => apply_quick(surface, prev, cur, palette, fonts, dirty),
    }
}

fn any_other_present(batteries: &[DeviceBattery; MAX_TRACKED_DEVICES]) -> bool {
    batteries[1..].iter().any(|b| b.present)
}

fn home_battery_changed(prev: &WristRenderSnapshot, cur: &WristRenderSnapshot) -> bool {
    if text::battery_changed(prev.batteries[0], cur.batteries[0]) {
        return true;
    }
    !cur.batteries[0].present
        && any_other_present(&prev.batteries) != any_other_present(&cur.batteries)
}

fn apply_home(
    surface: &mut GlassSurface,
    prev: &WristRenderSnapshot,
    cur: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    mut dirty: DirtyRect,
) -> DirtyRect {
    if prev.clock != cur.clock {
        let r = DirtyRect::from_tuple(WRIST_CLOCK_DIRTY_RECT);
        surface.restore_rect_from_base(r);
        home::draw_clock(surface, cur, palette, fonts);
        dirty = dirty.union(r);
    }
    let bat_hover = hover_press_changed(prev, cur, WristButtonAction::ToggleBatteryDetail);
    if bat_hover || home_battery_changed(prev, cur) {
        let r = DirtyRect::from_tuple(WRIST_HOME_BATTERY_DIRTY_RECT);
        surface.restore_rect_from_base(r);
        home::draw_hmd_battery(surface, cur, palette, fonts);
        dirty = dirty.union(r);
    }
    for def in DOCK_BUTTONS {
        if home::dock_visual_changed(prev, cur, def.action) {
            let r = DirtyRect::from_tuple(button_px_rect(def));
            surface.restore_rect_from_base(r);
            home::draw_dock_button(surface, cur, palette, def);
            dirty = dirty.union(r);
        }
    }
    dirty
}

fn apply_detail(
    surface: &mut GlassSurface,
    prev: &WristRenderSnapshot,
    cur: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    mut dirty: DirtyRect,
) -> DirtyRect {
    for slot in 0..MAX_TRACKED_DEVICES {
        if text::battery_changed(prev.batteries[slot], cur.batteries[slot])
            && let Some(rect) = battery_detail_row_rect(slot)
        {
            let r = DirtyRect::from_tuple(rect);
            surface.restore_rect_from_base(r);
            views::draw_battery_row(surface, cur, palette, fonts, slot);
            dirty = dirty.union(r);
        }
    }
    dirty
}

fn quick_row_changed(prev: &WristRenderSnapshot, cur: &WristRenderSnapshot, row: usize) -> bool {
    match row {
        0 => {
            prev.theme_name != cur.theme_name
                || hover_press_changed(prev, cur, WristButtonAction::CycleTheme)
        }
        1 => {
            prev.reduce_transparency != cur.reduce_transparency
                || hover_press_changed(prev, cur, WristButtonAction::ToggleReduceTransparency)
        }
        2 => {
            text::float_changed(prev.diagonal_meters, cur.diagonal_meters)
                || hover_press_changed(prev, cur, WristButtonAction::AdjustDiagonal(-1))
                || hover_press_changed(prev, cur, WristButtonAction::AdjustDiagonal(1))
        }
        3 => {
            prev.keyboard_layout != cur.keyboard_layout
                || prev.keyboard_size != cur.keyboard_size
                || hover_press_changed(prev, cur, WristButtonAction::ToggleKeyboardLayout)
                || hover_press_changed(prev, cur, WristButtonAction::CycleKeyboardSize)
        }
        4 => {
            prev.wrist_hand != cur.wrist_hand
                || hover_press_changed(prev, cur, WristButtonAction::ToggleWristHand)
        }
        5 => {
            prev.block_vr_input != cur.block_vr_input
                || hover_press_changed(prev, cur, WristButtonAction::ToggleBlockVrInput)
        }
        6 => {
            prev.language != cur.language
                || hover_press_changed(prev, cur, WristButtonAction::ToggleLanguage)
        }
        _ => false,
    }
}

fn apply_quick(
    surface: &mut GlassSurface,
    prev: &WristRenderSnapshot,
    cur: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    mut dirty: DirtyRect,
) -> DirtyRect {
    if hover_press_changed(prev, cur, WristButtonAction::ToggleQuickSettings) {
        let r = DirtyRect::from_tuple(views::quick_back_rect());
        surface.restore_rect_from_base(r);
        views::draw_quick_back(surface, cur, palette, fonts);
        dirty = dirty.union(r);
    }
    for row in 0..QUICK_SETTINGS_ROW_COUNT {
        if quick_row_changed(prev, cur, row) {
            let r = DirtyRect::from_tuple(views::quick_row_rect(row));
            surface.restore_rect_from_base(r);
            views::draw_quick_row(surface, cur, palette, fonts, row);
            dirty = dirty.union(r);
        }
    }
    dirty
}
