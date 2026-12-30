use domain::{ThemePalette, WristButtonAction, WristButtonDef, button_px_rect};

use crate::{GlassSurface, IconId};

use super::super::WristRenderSnapshot;

fn dock_icon(action: WristButtonAction) -> IconId {
    match action {
        WristButtonAction::AddWindow => IconId::Plus,
        WristButtonAction::ToggleDesktop => IconId::Monitor,
        WristButtonAction::ToggleKeyboard => IconId::Keyboard,
        WristButtonAction::ResetPose => IconId::Recenter,
        WristButtonAction::ToggleMediaPlayer => IconId::Music,
        WristButtonAction::ToggleSettings => IconId::Settings,
        WristButtonAction::ToggleBatteryDetail => IconId::Plus,
    }
}

pub(in super::super) fn draw_dock_button(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    def: &WristButtonDef,
) {
    let (x, y, w, h) = button_px_rect(def);
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let cx = fx + fw * 0.5;
    let cy = fy + fh * 0.5 - 4.0;
    let disabled = def.action == WristButtonAction::AddWindow && !snap.can_add_window;
    let hovered = !disabled && snap.hovered == Some(def.action);
    let pressed = !disabled && snap.pressed == Some(def.action);
    if hovered || pressed {
        let fill = if pressed {
            palette.surface_pressed
        } else {
            palette.surface_hover
        };
        surface.draw_circle(cx, cy, 28.0, fill);
    }
    let active = match def.action {
        WristButtonAction::ToggleDesktop => snap.desktop_visible,
        WristButtonAction::ToggleKeyboard => snap.keyboard_visible,
        WristButtonAction::ToggleMediaPlayer => snap.media_player_visible,
        WristButtonAction::ToggleSettings => snap.settings_visible,
        _ => false,
    };
    let color = if active {
        palette.accent
    } else if disabled {
        let alpha = (f32::from(palette.text_secondary.a()) * 0.45)
            .round()
            .clamp(0.0, 255.0) as u8;
        palette.text_secondary.with_alpha(alpha)
    } else {
        palette.text_primary
    };
    surface.draw_icon(
        dock_icon(def.action),
        cx - 14.0,
        cy - 14.0,
        28.0,
        2.2,
        color,
    );
    if active {
        surface.draw_circle(cx, fy + fh - 8.0, 3.0, palette.accent);
    }
}

pub(in super::super) fn dock_visual_changed(
    prev: &WristRenderSnapshot,
    cur: &WristRenderSnapshot,
    action: WristButtonAction,
) -> bool {
    if (prev.hovered == Some(action)) != (cur.hovered == Some(action))
        || (prev.pressed == Some(action)) != (cur.pressed == Some(action))
    {
        return true;
    }
    match action {
        WristButtonAction::AddWindow => prev.can_add_window != cur.can_add_window,
        WristButtonAction::ToggleDesktop => prev.desktop_visible != cur.desktop_visible,
        WristButtonAction::ToggleKeyboard => prev.keyboard_visible != cur.keyboard_visible,
        WristButtonAction::ToggleMediaPlayer => {
            prev.media_player_visible != cur.media_player_visible
        }
        WristButtonAction::ToggleSettings => prev.settings_visible != cur.settings_visible,
        _ => false,
    }
}
