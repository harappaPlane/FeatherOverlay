use domain::DesktopBarAction;
use tiny_skia::{Color, Pixmap};

use super::DesktopBarSnapshot;
use super::draw::{fill_rect, lock_rect, monitor_rect, stroke_rect};

pub(super) fn draw_lock_button(pixmap: &mut Pixmap, snapshot: &DesktopBarSnapshot) {
    let (x, y, w, h) = lock_rect();
    let hovered = snapshot.hovered == Some(DesktopBarAction::ToggleLock);
    let pressed = snapshot.pressed == Some(DesktopBarAction::ToggleLock);
    let (fill, border, icon) = if snapshot.locked {
        let fill = if pressed {
            Color::from_rgba8(255, 198, 96, 255)
        } else if hovered {
            Color::from_rgba8(248, 174, 72, 255)
        } else {
            Color::from_rgba8(232, 150, 48, 255)
        };
        (
            fill,
            Color::from_rgba8(255, 228, 168, 255),
            Color::from_rgba8(34, 24, 10, 255),
        )
    } else {
        let fill = if pressed {
            Color::from_rgba8(96, 120, 160, 255)
        } else if hovered {
            Color::from_rgba8(76, 96, 132, 255)
        } else {
            Color::from_rgba8(54, 66, 88, 255)
        };
        (
            fill,
            Color::from_rgba8(120, 146, 190, 255),
            Color::from_rgba8(228, 236, 250, 255),
        )
    };
    fill_rect(pixmap, x, y, w, h, fill);
    stroke_rect(pixmap, x, y, w, h, border);

    let body_w = w * 0.52;
    let body_h = h * 0.36;
    let body_x = x + (w - body_w) * 0.5;
    let body_y = y + h * 0.52;
    fill_rect(pixmap, body_x, body_y, body_w, body_h, icon);
    let key_w = (w * 0.09).max(4.0);
    let key_h = (h * 0.16).max(5.0);
    fill_rect(
        pixmap,
        body_x + (body_w - key_w) * 0.5,
        body_y + (body_h - key_h) * 0.5,
        key_w,
        key_h,
        Color::from_rgba8(22, 26, 34, 255),
    );

    let post = (w * 0.09).max(4.0);
    let left = body_x + body_w * 0.16;
    let right = body_x + body_w * 0.84 - post;
    let top = if snapshot.locked {
        y + h * 0.24
    } else {
        y + h * 0.12
    };
    let left_bottom = if snapshot.locked {
        body_y
    } else {
        top + h * 0.18
    };
    fill_rect(pixmap, left, top, right + post - left, post, icon);
    fill_rect(pixmap, left, top, post, left_bottom - top, icon);
    fill_rect(pixmap, right, top, post, body_y - top, icon);
}

pub(super) fn draw_monitor_button(pixmap: &mut Pixmap, snapshot: &DesktopBarSnapshot) {
    let (x, y, w, h) = monitor_rect();
    let hovered = snapshot.hovered == Some(DesktopBarAction::ToggleMonitorPicker);
    let pressed = snapshot.pressed == Some(DesktopBarAction::ToggleMonitorPicker);
    let fill = if pressed {
        Color::from_rgba8(62, 124, 228, 255)
    } else if snapshot.picker_open {
        Color::from_rgba8(48, 100, 188, 255)
    } else if hovered {
        Color::from_rgba8(76, 96, 132, 255)
    } else {
        Color::from_rgba8(54, 66, 88, 255)
    };
    let border = if hovered || pressed || snapshot.picker_open {
        Color::from_rgba8(170, 204, 255, 255)
    } else {
        Color::from_rgba8(120, 146, 190, 255)
    };
    fill_rect(pixmap, x, y, w, h, fill);
    stroke_rect(pixmap, x, y, w, h, border);

    let icon = Color::from_rgba8(232, 240, 255, 255);
    let screen_w = w * 0.62;
    let screen_h = h * 0.40;
    let screen_x = x + (w - screen_w) * 0.5;
    let screen_y = y + h * 0.18;
    fill_rect(pixmap, screen_x, screen_y, screen_w, screen_h, icon);
    let bezel = 3.0;
    fill_rect(
        pixmap,
        screen_x + bezel,
        screen_y + bezel,
        (screen_w - bezel * 2.0).max(2.0),
        (screen_h - bezel * 2.0).max(2.0),
        fill,
    );
    let neck_w = (w * 0.10).max(4.0);
    let neck_y = screen_y + screen_h;
    fill_rect(
        pixmap,
        x + (w - neck_w) * 0.5,
        neck_y,
        neck_w,
        h * 0.14,
        icon,
    );
    let base_w = w * 0.46;
    fill_rect(
        pixmap,
        x + (w - base_w) * 0.5,
        neck_y + h * 0.14,
        base_w,
        (h * 0.07).max(3.0),
        icon,
    );
}
