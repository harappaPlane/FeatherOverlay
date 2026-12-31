use domain::{Rgba8, SettingsRect};
use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

use super::paint::Painter;
use super::paint_paths::{circle_path, rounded_rect_path, to_color};

impl Painter<'_> {
    /// Draws a circular two-tone swatch (left half `left`, right half `right`) with a ring.
    pub(crate) fn two_tone_circle(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        left: Rgba8,
        right: Rgba8,
        ring: Rgba8,
    ) {
        if !r.is_finite() || r <= 0.0 {
            return;
        }
        self.circle(cx, cy, r, left);
        let (x, y) = (self.abs_x(cx), self.abs_y(cy));
        let k = r * 0.552_284_8;
        let mut pb = PathBuilder::new();
        pb.move_to(x, y - r);
        pb.cubic_to(x + k, y - r, x + r, y - k, x + r, y);
        pb.cubic_to(x + r, y + k, x + k, y + r, x, y + r);
        pb.close();
        if let Some(path) = pb.finish() {
            self.fill_path(&path, right);
        }
        if let Some(path) = circle_path(x, y, r) {
            self.stroke_path(&path, 1.0, ring);
        }
    }

    /// Draws a pill-shaped slider track clipped progress fill.
    pub(crate) fn pill_progress(
        &mut self,
        track: SettingsRect,
        ratio: f32,
        bg: Rgba8,
        fill: Rgba8,
    ) {
        let SettingsRect { x, y, w, h } = track;
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.pill(x, y, w, h, bg);
        if ratio <= 0.0 {
            return;
        }
        let Some(rect) = Rect::from_xywh(self.abs_x(x), self.abs_y(y), w, h) else {
            return;
        };
        let Some(path) = rounded_rect_path(rect, h * 0.5) else {
            return;
        };
        let Some(mut mask) = Mask::new(self.pixmap.width(), self.pixmap.height()) else {
            return;
        };
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        let Some(fill_rect) = Rect::from_xywh(self.abs_x(x), self.abs_y(y), w * ratio, h) else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(to_color(self.color(fill)));
        self.pixmap
            .fill_rect(fill_rect, &paint, Transform::identity(), Some(&mask));
    }

    /// Fills a rectangle whose left corners are rounded and right corners are square.
    pub(crate) fn left_rounded_fill(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Rgba8,
    ) {
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let (x0, y0) = (self.abs_x(x), self.abs_y(y));
        let (x1, y1) = (x0 + w, y0 + h);
        let r = radius.clamp(0.0, w.min(h) * 0.5);
        let c = r * (1.0 - 0.552_284_8);
        let mut pb = PathBuilder::new();
        pb.move_to(x0 + r, y0);
        pb.line_to(x1, y0);
        pb.line_to(x1, y1);
        pb.line_to(x0 + r, y1);
        pb.cubic_to(x0 + c, y1, x0, y1 - c, x0, y1 - r);
        pb.line_to(x0, y0 + r);
        pb.cubic_to(x0, y0 + c, x0 + c, y0, x0 + r, y0);
        pb.close();
        if let Some(path) = pb.finish() {
            self.fill_path(&path, color);
        }
    }

    /// Draws a quarter-circle stroke from the left point to the top point of a circle.
    pub(crate) fn arc_left_top(&mut self, cx: f32, cy: f32, r: f32, width: f32, color: Rgba8) {
        if !r.is_finite() || r <= 0.0 {
            return;
        }
        let (x, y) = (self.abs_x(cx), self.abs_y(cy));
        let k = r * 0.552_284_8;
        let mut pb = PathBuilder::new();
        pb.move_to(x - r, y);
        pb.cubic_to(x - r, y - k, x - k, y - r, x, y - r);
        if let Some(path) = pb.finish() {
            self.stroke_path(&path, width, color);
        }
    }
}

/// Composites `src` onto `dst` at integer origin `(x, y)` using `SourceOver`.
pub(crate) fn blit(dst: &mut Pixmap, x: i32, y: i32, src: &Pixmap) {
    dst.draw_pixmap(
        x,
        y,
        src.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
