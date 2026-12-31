use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path,
    PathBuilder, Pixmap, Point, Rect, SpreadMode, Stroke, Transform,
};

use super::paint_paths::rounded_rect_path;

/// Draws the `64 x 64` FeatherOverlay logo (`assets/logo/icon.svg`) at `(x, y)`.
pub(super) fn draw(pixmap: &mut Pixmap, x: f32, y: f32, size: f32) {
    if !x.is_finite() || !y.is_finite() || !size.is_finite() || size <= 0.0 {
        return;
    }
    let s = size / 64.0;
    let fx = |vx: f32| x + (vx + 1.0) * s;
    let fy = |vy: f32| y + (vy - 1.2) * s;

    let bg = Rect::from_xywh(x + 2.0 * s, y + 2.0 * s, 60.0 * s, 60.0 * s)
        .and_then(|rect| rounded_rect_path(rect, 15.0 * s));
    if let Some(bg) = bg {
        fill_gradient(
            pixmap,
            &bg,
            (y + 2.0 * s, y + 62.0 * s),
            [
                Color::from_rgba8(0x35, 0xB9, 0x9B, 224),
                Color::from_rgba8(0x16, 0x8A, 0x84, 235),
            ],
            None,
        );
    }

    let border = Rect::from_xywh(x + 2.5 * s, y + 2.5 * s, 59.0 * s, 59.0 * s)
        .and_then(|rect| rounded_rect_path(rect, 14.5 * s));
    if let Some(border) = border {
        fill_gradient(
            pixmap,
            &border,
            (y + 2.5 * s, y + 61.5 * s),
            [
                Color::from_rgba8(255, 255, 255, 179),
                Color::from_rgba8(255, 255, 255, 46),
            ],
            Some(s),
        );
    }

    let mut pb = PathBuilder::new();
    pb.move_to(fx(17.0), fy(47.0));
    pb.cubic_to(fx(13.0), fy(31.0), fx(25.0), fy(13.0), fx(51.0), fy(12.0));
    pb.cubic_to(fx(52.0), fy(21.0), fx(49.0), fy(29.0), fx(45.0), fy(34.0));
    pb.line_to(fx(37.0), fy(35.5));
    pb.line_to(fx(41.0), fy(39.5));
    pb.cubic_to(fx(35.0), fy(46.0), fx(26.0), fy(49.0), fx(17.0), fy(47.0));
    pb.close();
    let Some(feather) = pb.finish() else {
        return;
    };
    fill_solid(
        pixmap,
        &feather,
        Color::from_rgba8(255, 255, 255, 184),
        None,
    );

    let mut hp = PathBuilder::new();
    hp.move_to(fx(10.0), fy(54.9));
    hp.line_to(fx(56.0), fy(6.5));
    hp.line_to(fx(56.0), fy(0.0));
    hp.line_to(fx(10.0), fy(0.0));
    hp.close();
    if let Some(highlight) = hp.finish()
        && let Some(mut mask) = Mask::new(pixmap.width(), pixmap.height())
    {
        mask.fill_path(&feather, FillRule::Winding, true, Transform::identity());
        fill_solid(
            pixmap,
            &highlight,
            Color::from_rgba8(255, 255, 255, 255),
            Some(&mask),
        );
    }

    draw_segment(
        pixmap,
        fx(12.5),
        fy(52.5),
        fx(20.0),
        fy(44.0),
        4.2 * s,
        Color::from_rgba8(255, 255, 255, 255),
    );
    draw_segment(
        pixmap,
        fx(20.5),
        fy(43.5),
        fx(39.0),
        fy(24.0),
        2.6 * s,
        Color::from_rgba8(0x16, 0x8A, 0x84, 255),
    );
}

fn fill_gradient(
    pixmap: &mut Pixmap,
    path: &Path,
    y_range: (f32, f32),
    colors: [Color; 2],
    stroke_width: Option<f32>,
) {
    let Some(shader) = LinearGradient::new(
        Point::from_xy(0.0, y_range.0),
        Point::from_xy(0.0, y_range.1),
        vec![
            GradientStop::new(0.0, colors[0]),
            GradientStop::new(1.0, colors[1]),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    if let Some(width) = stroke_width {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(path, &paint, &stroke, Transform::identity(), None);
    } else {
        pixmap.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn fill_solid(pixmap: &mut Pixmap, path: &Path, color: Color, mask: Option<&Mask>) {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(color);
    pixmap.fill_path(path, &paint, FillRule::Winding, Transform::identity(), mask);
}

fn draw_segment(pixmap: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(color);
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}
