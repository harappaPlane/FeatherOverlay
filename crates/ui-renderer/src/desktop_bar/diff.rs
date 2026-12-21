use domain::{
    BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_SETTINGS_BUTTON_PX, DESKTOP_BAR_TEX_HEIGHT,
    DESKTOP_BAR_TEX_WIDTH, DESKTOP_FPS_PRESETS, DIRTY_RECT_MARGIN_PX, DesktopBarAction,
    MAX_MONITORS, ThemePalette, fps_chip_px_rect, monitor_chip_px_rect,
};

use crate::{DirtyRect, FontCache, GlassSurface};

use super::DesktopBarRenderSnapshot;
use super::draw;
use super::popover::{self, OPACITY_SECTION_PX};

fn hover_press_changed(
    prev: &DesktopBarRenderSnapshot,
    cur: &DesktopBarRenderSnapshot,
    action: DesktopBarAction,
) -> bool {
    (prev.hovered == Some(action)) != (cur.hovered == Some(action))
        || (prev.pressed == Some(action)) != (cur.pressed == Some(action))
}

fn is_opacity_action(action: Option<DesktopBarAction>) -> bool {
    matches!(action, Some(DesktopBarAction::SetOpacityPercent(_)))
}

fn restore_region(
    surface: &mut GlassSurface,
    raw: (u32, u32, u32, u32),
    dirty: DirtyRect,
) -> DirtyRect {
    let expanded = DirtyRect::from_tuple(raw).with_margin(
        DIRTY_RECT_MARGIN_PX,
        DESKTOP_BAR_TEX_WIDTH,
        DESKTOP_BAR_TEX_HEIGHT,
    );
    surface.restore_rect_from_base(expanded);
    dirty.union(expanded)
}

pub(super) fn apply_partial(
    surface: &mut GlassSurface,
    prev: &DesktopBarRenderSnapshot,
    cur: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> DirtyRect {
    let mut dirty = DirtyRect::default();

    if prev.locked != cur.locked || hover_press_changed(prev, cur, DesktopBarAction::ToggleLock) {
        dirty = restore_region(surface, BAR_LOCK_BUTTON_PX, dirty);
        draw::draw_lock_button(surface, cur, palette);
    }

    if prev.locked != cur.locked
        || (!cur.locked && hover_press_changed(prev, cur, DesktopBarAction::ToggleSettings))
    {
        dirty = restore_region(surface, BAR_SETTINGS_BUTTON_PX, dirty);
        draw::draw_settings_button(surface, cur, palette);
    }

    if hover_press_changed(prev, cur, DesktopBarAction::DeleteWindow) {
        dirty = restore_region(surface, BAR_DELETE_BUTTON_PX, dirty);
        draw::draw_delete_button(surface, cur, palette);
    }

    if !cur.settings_open {
        return dirty;
    }

    let count = cur.monitor_count.min(MAX_MONITORS);
    for idx in 0..count {
        let sel_changed = (prev.current_monitor_idx == idx) != (cur.current_monitor_idx == idx);
        if (sel_changed || hover_press_changed(prev, cur, DesktopBarAction::SelectMonitor(idx)))
            && let Some(rect) = monitor_chip_px_rect(idx)
        {
            dirty = restore_region(surface, rect, dirty);
            popover::draw_monitor_chip(surface, cur, palette, fonts, idx);
        }
    }

    for (idx, &fps) in DESKTOP_FPS_PRESETS.iter().enumerate() {
        let sel_changed = (prev.fps == fps) != (cur.fps == fps);
        if (sel_changed || hover_press_changed(prev, cur, DesktopBarAction::SetFps(fps)))
            && let Some(rect) = fps_chip_px_rect(idx)
        {
            dirty = restore_region(surface, rect, dirty);
            popover::draw_fps_chip(surface, cur, palette, fonts, idx);
        }
    }

    let opacity_changed = popover::clamp_opacity(prev.opacity_percent)
        != popover::clamp_opacity(cur.opacity_percent)
        || is_opacity_action(prev.hovered) != is_opacity_action(cur.hovered)
        || is_opacity_action(prev.pressed) != is_opacity_action(cur.pressed);
    if opacity_changed {
        dirty = restore_region(surface, OPACITY_SECTION_PX, dirty);
        popover::draw_opacity_section(surface, cur, palette, fonts);
    }

    dirty
}
