use domain::{
    SETTINGS_CLOSE_VISUAL_RECT, SETTINGS_GRAB_VISUAL_RECT, SettingsHitTarget, SettingsRect,
    ThemePalette,
};

use crate::IconId;

use super::SettingsSnapshot;
use super::paint::{self, Painter};

pub(super) fn draw(p: &mut Painter<'_>, snap: &SettingsSnapshot<'_>, palette: &ThemePalette) {
    draw_resize_grip(p, palette);
    draw_close_button(p, snap, palette);
    draw_grab_bar(p, snap, palette);
}

fn draw_resize_grip(p: &mut Painter<'_>, palette: &ThemePalette) {
    let color = paint::with_alpha(palette.text_secondary, 0.35);
    p.arc_left_top(1018.0, 654.0, 14.0, 1.3, color);
    p.arc_left_top(1018.0, 654.0, 8.0, 1.3, color);
}

fn draw_close_button(p: &mut Painter<'_>, snap: &SettingsSnapshot<'_>, palette: &ThemePalette) {
    let (x, y, w, h) = SETTINGS_CLOSE_VISUAL_RECT;
    let cx = x as f32 + w as f32 * 0.5;
    let cy = y as f32 + h as f32 * 0.5;
    let radius = w as f32 * 0.5;
    let hovered = snap.state.hovered == Some(SettingsHitTarget::CloseButton);
    let pressed = snap.state.pressed == Some(SettingsHitTarget::CloseButton);
    p.circle(cx, cy, radius, palette.panel_bg);
    if hovered || pressed {
        let fill = if pressed {
            palette.surface_pressed
        } else {
            palette.surface_hover
        };
        p.circle(cx, cy, radius, fill);
    }
    let border = if hovered || pressed {
        palette.border_hover
    } else {
        palette.border
    };
    p.stroke_circle(cx, cy, radius - 0.5, 1.0, border);
    p.icon(
        IconId::Close,
        cx - 10.0,
        cy - 10.0,
        20.0,
        1.7,
        palette.text_primary,
    );
}

fn draw_grab_bar(p: &mut Painter<'_>, snap: &SettingsSnapshot<'_>, palette: &ThemePalette) {
    let (x, y, w, h) = SETTINGS_GRAB_VISUAL_RECT;
    let (gx, gy, gw, gh) = (x as f32, y as f32, w as f32, h as f32);
    let hovered = snap.state.hovered == Some(SettingsHitTarget::GrabBar);
    let pressed = snap.state.pressed == Some(SettingsHitTarget::GrabBar);
    p.pill(gx, gy, gw, gh, palette.panel_bg);
    if hovered || pressed {
        p.pill(gx, gy, gw, gh, paint::with_alpha(palette.accent, 0.16));
    }
    let border = if hovered || pressed {
        palette.border_hover
    } else {
        palette.border
    };
    let grab_rect = SettingsRect {
        x: gx + 0.5,
        y: gy + 0.5,
        w: gw - 1.0,
        h: gh - 1.0,
    };
    p.rounded_box(
        grab_rect,
        grab_rect.h * 0.5 - 0.5,
        None,
        Some((border, 1.0)),
    );
    let bar_w = 64.0;
    let bar_h = 3.0;
    let bx = gx + (gw - bar_w) * 0.5;
    let by = gy + (gh - bar_h) * 0.5;
    let bar_color = if hovered || pressed {
        palette.accent
    } else {
        paint::with_alpha(palette.text_secondary, 0.6)
    };
    p.pill(bx, by, bar_w, bar_h, bar_color);
}
