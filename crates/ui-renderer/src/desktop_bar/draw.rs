use domain::{
    BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_SETTINGS_BUTTON_PX, BORDER_WIDTH_PX,
    BUTTON_RADIUS_PX, DesktopBarAction, Rgba8, ThemePalette,
};

use crate::{GlassSurface, IconId, RectF};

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
) {
    draw_lock_button(surface, snap, palette);
    draw_settings_button(surface, snap, palette);
    draw_delete_button(surface, snap, palette);
}

pub(super) fn draw_lock_button(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
) {
    let rf = inset_rect(BAR_LOCK_BUTTON_PX);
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

pub(super) fn draw_settings_button(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
) {
    let rf = inset_rect(BAR_SETTINGS_BUTTON_PX);
    let disabled = snap.locked;
    let hovered = !disabled && snap.hovered == Some(DesktopBarAction::ToggleSettings);
    let pressed = !disabled && snap.pressed == Some(DesktopBarAction::ToggleSettings);
    let (fill, stroke, icon_color) = if disabled {
        (
            palette.surface_muted,
            None,
            with_alpha(palette.text_secondary, 0.45),
        )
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
    let rf = inset_rect(BAR_DELETE_BUTTON_PX);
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
