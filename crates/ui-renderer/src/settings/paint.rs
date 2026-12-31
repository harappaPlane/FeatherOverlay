use domain::{Rgba8, SettingsRect};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

pub(crate) use super::paint_paths::with_alpha;
use super::paint_paths::{circle_path, rounded_rect_path, to_color};
use crate::{FontCache, FontRole, IconId};

/// Offset-aware `tiny-skia` painter shared by all settings panel draw modules.
pub(crate) struct Painter<'a> {
    pub(crate) pixmap: &'a mut Pixmap,
    pub(crate) ox: f32,
    pub(crate) oy: f32,
    pub(crate) alpha: f32,
}

impl<'a> Painter<'a> {
    pub(crate) fn new(pixmap: &'a mut Pixmap, ox: f32, oy: f32) -> Self {
        Self {
            pixmap,
            ox,
            oy,
            alpha: 1.0,
        }
    }

    pub(crate) fn abs_x(&self, x: f32) -> f32 {
        x + self.ox
    }

    pub(crate) fn abs_y(&self, y: f32) -> f32 {
        y + self.oy
    }

    pub(crate) fn color(&self, color: Rgba8) -> Rgba8 {
        with_alpha(color, self.alpha)
    }

    pub(crate) fn fill_path(&mut self, path: &Path, color: Rgba8) {
        let color = self.color(color);
        if color.a() == 0 {
            return;
        }
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(to_color(color));
        self.pixmap
            .fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    pub(crate) fn stroke_path(&mut self, path: &Path, width: f32, color: Rgba8) {
        let color = self.color(color);
        if color.a() == 0 || !width.is_finite() || width <= 0.0 {
            return;
        }
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(to_color(color));
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pixmap
            .stroke_path(path, &paint, &stroke, Transform::identity(), None);
    }

    pub(crate) fn rounded_box(
        &mut self,
        box_rect: SettingsRect,
        radius: f32,
        fill: Option<Rgba8>,
        stroke: Option<(Rgba8, f32)>,
    ) {
        let SettingsRect { x, y, w, h } = box_rect;
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return;
        }
        let Some(rect) = Rect::from_xywh(self.abs_x(x), self.abs_y(y), w, h) else {
            return;
        };
        let Some(path) = rounded_rect_path(rect, radius) else {
            return;
        };
        if let Some(color) = fill {
            self.fill_path(&path, color);
        }
        if let Some((color, width)) = stroke {
            self.stroke_path(&path, width, color);
        }
    }

    pub(crate) fn pill(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba8) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let box_rect = SettingsRect { x, y, w, h };
        self.rounded_box(box_rect, w.min(h) * 0.5, Some(color), None);
    }

    pub(crate) fn circle(&mut self, cx: f32, cy: f32, r: f32, color: Rgba8) {
        if let Some(path) = circle_path(self.abs_x(cx), self.abs_y(cy), r) {
            self.fill_path(&path, color);
        }
    }

    pub(crate) fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, color: Rgba8) {
        if let Some(path) = circle_path(self.abs_x(cx), self.abs_y(cy), r) {
            self.stroke_path(&path, width, color);
        }
    }

    pub(crate) fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Rgba8) {
        let mut pb = PathBuilder::new();
        pb.move_to(self.abs_x(x0), self.abs_y(y0));
        pb.line_to(self.abs_x(x1), self.abs_y(y1));
        if let Some(path) = pb.finish() {
            self.stroke_path(&path, width, color);
        }
    }

    pub(crate) fn icon(
        &mut self,
        icon: IconId,
        x: f32,
        y: f32,
        size: f32,
        stroke_width: f32,
        color: Rgba8,
    ) {
        let color = self.color(color);
        crate::icons::draw_icon_on(
            self.pixmap,
            icon,
            self.abs_x(x),
            self.abs_y(y),
            size,
            stroke_width,
            color,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn text(
        &mut self,
        fonts: &mut FontCache,
        role: FontRole,
        px: f32,
        text: &str,
        x: f32,
        baseline_y: f32,
        color: Rgba8,
    ) -> f32 {
        let color = self.color(color);
        fonts.draw_text_on(
            self.pixmap,
            role,
            px,
            text,
            self.abs_x(x),
            self.abs_y(baseline_y),
            color,
            None,
        )
    }

    pub(crate) fn measure(
        &mut self,
        fonts: &mut FontCache,
        role: FontRole,
        px: f32,
        text: &str,
    ) -> f32 {
        fonts.measure_text(role, px, text)
    }
}
