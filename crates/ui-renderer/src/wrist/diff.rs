use domain::{
    DOCK_BUTTONS, DeviceBattery, MAX_TRACKED_DEVICES, ThemePalette, WRIST_CLOCK_DIRTY_RECT,
    WRIST_HOME_BATTERY_DIRTY_RECT, WristButtonAction, button_px_rect,
};

use crate::{DirtyRect, FontCache, GlassSurface};

use super::text;
use super::{WristRenderSnapshot, home};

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
    apply_home(surface, prev, cur, palette, fonts, DirtyRect::default())
}

fn any_other_present(batteries: &[DeviceBattery; MAX_TRACKED_DEVICES]) -> bool {
    batteries[1..].iter().any(|b| b.present)
}

fn home_battery_changed(prev: &WristRenderSnapshot, cur: &WristRenderSnapshot) -> bool {
    if prev.battery_detail_open != cur.battery_detail_open {
        return true;
    }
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
