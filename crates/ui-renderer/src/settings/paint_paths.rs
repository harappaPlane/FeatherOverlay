use domain::Rgba8;
use tiny_skia::{Color, Path, PathBuilder, Rect};

const CORNER_KAPPA: f32 = 0.552_284_8;

/// Scales `color` alpha by `scale` (clamped to `0.0..=1.0`).
pub(crate) fn with_alpha(color: Rgba8, scale: f32) -> Rgba8 {
    if !scale.is_finite() {
        return color;
    }
    let a = (f32::from(color.a()) * scale.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8;
    color.with_alpha(a)
}

pub(crate) fn to_color(c: Rgba8) -> Color {
    Color::from_rgba8(c.r(), c.g(), c.b(), c.a())
}

pub(crate) fn rounded_rect_path(rect: Rect, radius: f32) -> Option<Path> {
    let r = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    if !r.is_finite() || r <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    let (x0, y0, x1, y1) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let k = r * (1.0 - CORNER_KAPPA);
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - k, y0, x1, y0 + k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - k, x1 - k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + k, y1, x0, y1 - k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + k, x0 + k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

pub(crate) fn circle_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r <= 0.0 {
        return None;
    }
    let k = r * CORNER_KAPPA;
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r);
    pb.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    pb.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    pb.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    pb.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    pb.close();
    pb.finish()
}
