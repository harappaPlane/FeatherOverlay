use domain::{LOCK_BUTTON_RECT, MONITOR_BUTTON_RECT};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use super::icons::{draw_lock_button, draw_monitor_button};
use super::picker::draw_picker;
use super::{DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarSnapshot};

pub(super) const W: f32 = DESKTOP_BAR_TEX_WIDTH as f32;
pub(super) const H: f32 = DESKTOP_BAR_TEX_HEIGHT as f32;

pub fn draw_desktop_bar(pixmap: &mut Pixmap, snapshot: &DesktopBarSnapshot) {
    pixmap.fill(Color::from_rgba8(0, 0, 0, 0));
    draw_lock_button(pixmap, snapshot);
    if snapshot.locked {
        return;
    }
    draw_monitor_button(pixmap, snapshot);
    if snapshot.picker_open {
        draw_picker(pixmap, snapshot);
    }
}

pub(super) fn rect_px(bounds: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (u_min, v_min, u_max, v_max) = bounds;
    (
        u_min * W,
        v_min * H,
        (u_max - u_min) * W,
        (v_max - v_min) * H,
    )
}

pub(super) fn lock_rect() -> (f32, f32, f32, f32) {
    rect_px(LOCK_BUTTON_RECT)
}

pub(super) fn monitor_rect() -> (f32, f32, f32, f32) {
    rect_px(MONITOR_BUTTON_RECT)
}

pub(super) fn fill_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let mut paint = Paint::default();
        paint.set_color(color);
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

pub(super) fn stroke_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let mut pb = PathBuilder::new();
        pb.push_rect(rect);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(color);
            let stroke = Stroke {
                width: 2.0,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}
