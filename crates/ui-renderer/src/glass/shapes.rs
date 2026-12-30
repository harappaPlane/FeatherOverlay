use domain::{Rgba8, ThemePalette};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use super::{GlassSurface, RectF, rounded_rect_path, to_color};
use crate::{FontCache, FontRole, IconId};

fn paint_path(pixmap: &mut Pixmap, path: &Path, fill: Option<Rgba8>, stroke: Option<(Rgba8, f32)>) {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    if let Some(color) = fill {
        paint.set_color(to_color(color));
        pixmap.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    if let Some((color, width)) = stroke
        && width.is_finite()
        && width > 0.0
    {
        paint.set_color(to_color(color));
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(path, &paint, &stroke, Transform::identity(), None);
    }
}

impl GlassSurface {
    /// Draws a filled rounded rectangle with optional stroke into the work buffer.
    pub fn draw_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f32,
        fill: Rgba8,
        stroke: Option<(Rgba8, f32)>,
    ) {
        if !rect.is_valid() || !radius.is_finite() {
            return;
        }
        let Some(sk_rect) = rect.to_skia() else {
            return;
        };
        let Some(path) = rounded_rect_path(sk_rect, radius.max(0.0)) else {
            return;
        };
        paint_path(&mut self.work, &path, Some(fill), stroke);
    }

    /// Paints `path` with optional fill and stroke into the work buffer.
    pub fn draw_path_fill_stroke(
        &mut self,
        path: &Path,
        fill: Option<Rgba8>,
        stroke: Option<(Rgba8, f32)>,
    ) {
        paint_path(&mut self.work, path, fill, stroke);
    }

    /// Paints `path` with optional fill and stroke into the cached base buffer.
    pub fn draw_base_path_fill_stroke(
        &mut self,
        path: &Path,
        fill: Option<Rgba8>,
        stroke: Option<(Rgba8, f32)>,
    ) {
        paint_path(&mut self.base, path, fill, stroke);
    }

    /// Draws a filled pill (fully rounded capsule).
    pub fn draw_pill(&mut self, rect: RectF, fill: Rgba8) {
        if !rect.is_valid() {
            return;
        }
        let radius = rect.width.min(rect.height) * 0.5;
        self.draw_rounded_rect(rect, radius, fill, None);
    }

    /// Draws a pill track with a rounded-clipped progress fill.
    pub fn draw_pill_progress(&mut self, track: RectF, ratio: f32, bg: Rgba8, fill: Rgba8) {
        if !track.is_valid() {
            return;
        }
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.draw_pill(track, bg);
        if ratio <= 0.0 {
            return;
        }
        let Some(sk_track) = track.to_skia() else {
            return;
        };
        let radius = track.width.min(track.height) * 0.5;
        let Some(path) = rounded_rect_path(sk_track, radius) else {
            return;
        };
        let Some(mut mask) = tiny_skia::Mask::new(self.work.width(), self.work.height()) else {
            return;
        };
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        let Some(fill_rect) =
            tiny_skia::Rect::from_xywh(track.x, track.y, track.width * ratio, track.height)
        else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(to_color(fill));
        self.work
            .fill_rect(fill_rect, &paint, Transform::identity(), Some(&mask));
    }

    /// Draws a filled circle into the work buffer.
    pub fn draw_circle(&mut self, cx: f32, cy: f32, radius: f32, fill: Rgba8) {
        if !cx.is_finite() || !cy.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.push_circle(cx, cy, radius);
        if let Some(path) = pb.finish() {
            paint_path(&mut self.work, &path, Some(fill), None);
        }
    }

    /// Draws a slider track, active fill, and circular knob.
    pub fn draw_slider(&mut self, rect: RectF, ratio: f32, palette: &ThemePalette) {
        if !rect.is_valid() {
            return;
        }
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.draw_pill_progress(rect, ratio, palette.surface_muted, palette.accent);
        let cx = rect.x + rect.width * ratio;
        let cy = rect.y + rect.height * 0.5;
        let knob_r = (rect.height * 0.75).max(2.0);
        self.draw_circle(cx, cy, knob_r, palette.text_primary);
    }

    /// Draws a bundled vector icon into the work buffer.
    pub fn draw_icon(
        &mut self,
        icon: IconId,
        x: f32,
        y: f32,
        size: f32,
        stroke_width: f32,
        color: Rgba8,
    ) {
        crate::icons::draw_icon_on(&mut self.work, icon, x, y, size, stroke_width, color);
    }

    /// Draws a single line of text into the work buffer and returns its advance.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        fonts: &mut FontCache,
        role: FontRole,
        px: f32,
        text: &str,
        x: f32,
        baseline_y: f32,
        color: Rgba8,
        shadow: Option<Rgba8>,
    ) -> f32 {
        fonts.draw_text_on(&mut self.work, role, px, text, x, baseline_y, color, shadow)
    }
}
