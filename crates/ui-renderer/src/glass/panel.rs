use domain::{BORDER_WIDTH_PX, GLASS_EDGE_BOTTOM_PX, GLASS_EDGE_TOP_PX, ThemePalette};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Pixmap, Point, Rect,
    SpreadMode, Stroke, Transform,
};

use super::{GlassSurface, RectF, rounded_rect_path, to_color};

fn fill_rect_masked(pixmap: &mut Pixmap, rect: Rect, color: tiny_skia::Color, mask: &Mask) {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(color);
    pixmap.fill_rect(rect, &paint, Transform::identity(), Some(mask));
}

fn paint_glass_panel(pixmap: &mut Pixmap, rect: RectF, radius: f32, palette: &ThemePalette) {
    if !rect.is_valid() || !radius.is_finite() {
        return;
    }
    let Some(sk_rect) = rect.to_skia() else {
        return;
    };
    let Some(path) = rounded_rect_path(sk_rect, radius.max(0.0)) else {
        return;
    };
    let mut fill = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    fill.set_color(to_color(palette.panel_bg));
    pixmap.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);

    let (w, h) = (pixmap.width(), pixmap.height());
    let Some(mut mask) = Mask::new(w, h) else {
        return;
    };
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());

    if let Some(shader) = LinearGradient::new(
        Point::from_xy(sk_rect.left(), sk_rect.top()),
        Point::from_xy(sk_rect.left(), sk_rect.bottom()),
        vec![
            GradientStop::new(0.0, to_color(palette.glass_sheen_top)),
            GradientStop::new(1.0, to_color(palette.glass_sheen_bottom)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let top_h = GLASS_EDGE_TOP_PX.min(sk_rect.height());
    if palette.glass_edge_top.a() > 0
        && let Some(strip) = Rect::from_xywh(sk_rect.left(), sk_rect.top(), sk_rect.width(), top_h)
    {
        fill_rect_masked(pixmap, strip, to_color(palette.glass_edge_top), &mask);
    }
    let bottom_h = GLASS_EDGE_BOTTOM_PX.min(sk_rect.height());
    if palette.glass_edge_bottom.a() > 0
        && let Some(strip) = Rect::from_xywh(
            sk_rect.left(),
            sk_rect.bottom() - bottom_h,
            sk_rect.width(),
            bottom_h,
        )
    {
        fill_rect_masked(pixmap, strip, to_color(palette.glass_edge_bottom), &mask);
    }

    if palette.border.a() > 0 {
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(to_color(palette.border));
        let stroke = Stroke {
            width: BORDER_WIDTH_PX,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        if let Some(inset) = inset_border_path(sk_rect, radius) {
            pixmap.stroke_path(&inset, &paint, &stroke, Transform::identity(), None);
        } else {
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}

fn inset_border_path(sk_rect: Rect, radius: f32) -> Option<tiny_skia::Path> {
    if sk_rect.width() <= BORDER_WIDTH_PX || sk_rect.height() <= BORDER_WIDTH_PX {
        return None;
    }
    let half = BORDER_WIDTH_PX * 0.5;
    let inset_rect = Rect::from_xywh(
        sk_rect.left() + half,
        sk_rect.top() + half,
        sk_rect.width() - BORDER_WIDTH_PX,
        sk_rect.height() - BORDER_WIDTH_PX,
    )?;
    let inset_radius = (radius.max(0.0) - half).max(0.0);
    rounded_rect_path(inset_rect, inset_radius)
}

impl GlassSurface {
    /// Paints the shared 4-step shadowless glass panel into the base layer.
    pub fn draw_base_glass_panel(&mut self, rect: RectF, radius: f32, palette: &ThemePalette) {
        paint_glass_panel(&mut self.base, rect, radius, palette);
    }

    /// Paints the shared 4-step shadowless glass panel into the work layer.
    pub fn draw_work_glass_panel(&mut self, rect: RectF, radius: f32, palette: &ThemePalette) {
        paint_glass_panel(&mut self.work, rect, radius, palette);
    }
}
