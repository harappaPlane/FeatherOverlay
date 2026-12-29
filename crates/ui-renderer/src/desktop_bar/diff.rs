use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DESKTOP_FPS_PRESETS, DIRTY_RECT_MARGIN_PX,
    DesktopBarAction, RADIAL_DIRTY_RECT_PX, ThemePalette, bar_button_px_rect_for, fps_chip_px_rect,
};

use crate::{DirtyRect, FontCache, GlassSurface};

use super::DesktopBarRenderSnapshot;
use super::draw;
use super::popover::{self, OPACITY_SECTION_PX};
use super::radial;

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
    if cur.radial_open {
        return apply_radial_partial(surface, prev, cur, palette, fonts);
    }

    let mut dirty = DirtyRect::default();
    let count = cur.monitor_count;

    if let Some(rect) = bar_button_px_rect_for(DesktopBarAction::ToggleLock, count)
        && (prev.locked != cur.locked
            || hover_press_changed(prev, cur, DesktopBarAction::ToggleLock))
    {
        dirty = restore_region(surface, rect, dirty);
        draw::draw_lock_button(surface, cur, palette);
    }

    if count >= 2
        && let Some(rect) = bar_button_px_rect_for(DesktopBarAction::MonitorSwitch, count)
        && (prev.locked != cur.locked
            || prev.current_monitor_idx != cur.current_monitor_idx
            || hover_press_changed(prev, cur, DesktopBarAction::MonitorSwitch))
    {
        dirty = restore_region(surface, rect, dirty);
        draw::draw_monitor_button(surface, cur, palette, fonts);
    }

    if let Some(rect) = bar_button_px_rect_for(DesktopBarAction::ToggleSettings, count)
        && (prev.locked != cur.locked
            || (!cur.locked && hover_press_changed(prev, cur, DesktopBarAction::ToggleSettings)))
    {
        dirty = restore_region(surface, rect, dirty);
        draw::draw_settings_button(surface, cur, palette);
    }

    if let Some(rect) = bar_button_px_rect_for(DesktopBarAction::DeleteWindow, count)
        && hover_press_changed(prev, cur, DesktopBarAction::DeleteWindow)
    {
        dirty = restore_region(surface, rect, dirty);
        draw::draw_delete_button(surface, cur, palette);
    }

    if !cur.settings_open {
        return dirty;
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

fn apply_radial_partial(
    surface: &mut GlassSurface,
    prev: &DesktopBarRenderSnapshot,
    cur: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> DirtyRect {
    if prev.radial_selected != cur.radial_selected
        || prev.current_monitor_idx != cur.current_monitor_idx
    {
        let expanded = DirtyRect::from_tuple(RADIAL_DIRTY_RECT_PX).with_margin(
            DIRTY_RECT_MARGIN_PX,
            DESKTOP_BAR_TEX_WIDTH,
            DESKTOP_BAR_TEX_HEIGHT,
        );
        surface.restore_rect_from_base(expanded);
        radial::draw_radial_foreground(surface, cur, palette, fonts);
        return expanded;
    }
    DirtyRect::default()
}
