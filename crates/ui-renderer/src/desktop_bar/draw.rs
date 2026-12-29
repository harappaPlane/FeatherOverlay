use domain::{
    BORDER_WIDTH_PX, BUTTON_RADIUS_PX, DesktopBarAction, MAX_MONITORS, Rgba8, ThemePalette,
    bar_button_px_rect_for,
};

use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::{DesktopBarRenderSnapshot, rect_from_tuple};

pub(super) fn with_alpha(color: Rgba8, scale: f32) -> Rgba8 {
    let alpha = (f32::from(color.a()) * scale).round().clamp(0.0, 255.0) as u8;
    color.with_alpha(alpha)
}

pub(super) fn inset_rect(raw: (u32, u32, u32, u32)) -> RectF {
    let r = rect_from_tuple(raw);
    RectF::new(
        r.x + 0.5,
        r.y + 0.5,
        (r.width - 1.0).max(1.0),
        (r.height - 1.0).max(1.0),
    )
}

pub(super) fn control_fill(pressed: bool, hovered: bool, palette: &ThemePalette) -> Rgba8 {
    if pressed {
        palette.surface_pressed
    } else if hovered {
        palette.surface_hover
    } else {
        palette.surface
    }
}

pub(super) fn border_stroke(
    hovered_or_pressed: bool,
    palette: &ThemePalette,
) -> Option<(Rgba8, f32)> {
    let color = if hovered_or_pressed {
        palette.border_hover
    } else {
        palette.border
    };
    (color.a() > 0).then_some((color, BORDER_WIDTH_PX))
}

fn action_rect(snap: &DesktopBarRenderSnapshot, action: DesktopBarAction) -> Option<RectF> {
    bar_button_px_rect_for(action, snap.monitor_count).map(inset_rect)
}

fn disabled_style(palette: &ThemePalette) -> (Rgba8, Option<(Rgba8, f32)>, Rgba8) {
    (
        palette.surface_muted,
        None,
        with_alpha(palette.text_secondary, 0.45),
    )
}

fn draw_centered_icon(surface: &mut GlassSurface, rf: RectF, icon: IconId, color: Rgba8) {
    let size = 32.0;
    let x = rf.x + (rf.width - size) * 0.5;
    let y = rf.y + (rf.height - size) * 0.5;
    surface.draw_icon(icon, x, y, size, 2.2, color);
}

pub(super) fn draw_upper_bar(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    draw_lock_button(surface, snap, palette);
    draw_monitor_button(surface, snap, palette, fonts);
    draw_settings_button(surface, snap, palette);
    draw_delete_button(surface, snap, palette);
}

pub(super) fn draw_lock_button(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
) {
    let Some(rf) = action_rect(snap, DesktopBarAction::ToggleLock) else {
        return;
    };
    let hovered = snap.hovered == Some(DesktopBarAction::ToggleLock);
    let pressed = snap.pressed == Some(DesktopBarAction::ToggleLock);
    let (fill, stroke, icon, icon_color) = if snap.locked {
        let scale = if pressed {
            0.34
        } else if hovered {
            0.26
        } else {
            0.18
        };
        (
            with_alpha(palette.warning, scale),
            Some((palette.warning, BORDER_WIDTH_PX.max(1.5))),
            IconId::Lock,
            palette.warning,
        )
    } else {
        (
            control_fill(pressed, hovered, palette),
            border_stroke(hovered || pressed, palette),
            IconId::LockOpen,
            palette.text_primary,
        )
    };
    surface.draw_rounded_rect(rf, BUTTON_RADIUS_PX, fill, stroke);
    draw_centered_icon(surface, rf, icon, icon_color);
}

pub(super) fn draw_monitor_button(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let Some(rf) = action_rect(snap, DesktopBarAction::MonitorSwitch) else {
        return;
    };
    let disabled = snap.locked;
    let hovered = !disabled && snap.hovered == Some(DesktopBarAction::MonitorSwitch);
    let pressed = !disabled && snap.pressed == Some(DesktopBarAction::MonitorSwitch);
    let (fill, stroke, color) = if disabled {
        disabled_style(palette)
    } else {
        (
            control_fill(pressed, hovered, palette),
            border_stroke(hovered || pressed, palette),
            palette.text_primary,
        )
    };
    surface.draw_rounded_rect(rf, BUTTON_RADIUS_PX, fill, stroke);
    let size = 34.0;
    let x = rf.x + (rf.width - size) * 0.5;
    let y = rf.y + (rf.height - size) * 0.5;
    surface.draw_icon(IconId::Monitor, x, y, size, 2.0, color);
    let digit = b'1' + snap.current_monitor_idx.min(MAX_MONITORS - 1) as u8;
    let buf = [digit];
    let label = core::str::from_utf8(&buf).unwrap_or("1");
    let w = fonts.measure_text(FontRole::UiMedium, 14.0, label);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        14.0,
        label,
        x + (size - w) * 0.5,
        y + size * (10.0 / 24.0) + 14.0 * 0.34,
        color,
        None,
    );
}

pub(super) fn draw_settings_button(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
) {
    let Some(rf) = action_rect(snap, DesktopBarAction::ToggleSettings) else {
        return;
    };
    let disabled = snap.locked;
    let hovered = !disabled && snap.hovered == Some(DesktopBarAction::ToggleSettings);
    let pressed = !disabled && snap.pressed == Some(DesktopBarAction::ToggleSettings);
    let (fill, stroke, icon_color) = if disabled {
        disabled_style(palette)
    } else if snap.settings_open {
        let stroke_color = if hovered || pressed {
            palette.border_hover
        } else {
            palette.accent
        };
        (
            palette.accent,
            Some((stroke_color, BORDER_WIDTH_PX)),
            palette.accent_text,
        )
    } else {
        (
            control_fill(pressed, hovered, palette),
            border_stroke(hovered || pressed, palette),
            palette.text_primary,
        )
    };
    surface.draw_rounded_rect(rf, BUTTON_RADIUS_PX, fill, stroke);
    draw_centered_icon(surface, rf, IconId::Sliders, icon_color);
}

pub(super) fn draw_delete_button(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
) {
    let Some(rf) = action_rect(snap, DesktopBarAction::DeleteWindow) else {
        return;
    };
    let hovered = snap.hovered == Some(DesktopBarAction::DeleteWindow);
    let pressed = snap.pressed == Some(DesktopBarAction::DeleteWindow);
    let fill = control_fill(pressed, hovered, palette);
    let stroke = if hovered || pressed {
        Some((palette.danger, BORDER_WIDTH_PX))
    } else {
        border_stroke(false, palette)
    };
    let icon_color = if hovered || pressed {
        palette.danger
    } else {
        palette.text_primary
    };
    surface.draw_rounded_rect(rf, BUTTON_RADIUS_PX, fill, stroke);
    draw_centered_icon(surface, rf, IconId::Trash, icon_color);
}
