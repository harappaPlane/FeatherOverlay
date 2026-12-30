use domain::{
    BORDER_WIDTH_PX, MAX_MONITORS, RADIAL_CENTER_PX, RADIAL_OUTER_RADIUS_PX, Rgba8, ThemePalette,
    radial_sector_angles,
};
use tiny_skia::{Path, PathBuilder};

use crate::{FontCache, FontRole, GlassSurface};

use super::DesktopBarRenderSnapshot;

const ARC_QUARTER_PI: f32 = core::f32::consts::FRAC_PI_2;

fn clamp_deadzone(px: u32) -> f32 {
    (px as f32).clamp(20.0, 120.0)
}

fn sector_count(monitor_count: usize) -> usize {
    monitor_count.clamp(2, MAX_MONITORS)
}

fn point_on_circle(cx: f32, cy: f32, radius: f32, theta: f32) -> (f32, f32) {
    (cx + radius * theta.sin(), cy - radius * theta.cos())
}

fn push_arc(pb: &mut PathBuilder, cx: f32, cy: f32, radius: f32, start: f32, end: f32) {
    let total = end - start;
    if !total.is_finite() || total == 0.0 {
        return;
    }
    let steps = ((total.abs() / ARC_QUARTER_PI).ceil() as usize).max(1);
    let seg = total / steps as f32;
    let k = (4.0 / 3.0) * (seg * 0.25).tan();
    let mut theta = start;
    for _ in 0..steps {
        let next = theta + seg;
        let (p0x, p0y) = point_on_circle(cx, cy, radius, theta);
        let (p3x, p3y) = point_on_circle(cx, cy, radius, next);
        let c1x = p0x + k * radius * theta.cos();
        let c1y = p0y + k * radius * theta.sin();
        let c2x = p3x - k * radius * next.cos();
        let c2y = p3y - k * radius * next.sin();
        pb.cubic_to(c1x, c1y, c2x, c2y, p3x, p3y);
        theta = next;
    }
}

fn annular_sector_path(
    cx: f32,
    cy: f32,
    r_in: f32,
    r_out: f32,
    start: f32,
    end: f32,
) -> Option<Path> {
    if !r_in.is_finite() || !r_out.is_finite() || r_in < 0.0 || r_out <= r_in {
        return None;
    }
    if !start.is_finite() || !end.is_finite() || end <= start {
        return None;
    }
    let mut pb = PathBuilder::new();
    let (sx, sy) = point_on_circle(cx, cy, r_out, start);
    pb.move_to(sx, sy);
    push_arc(&mut pb, cx, cy, r_out, start, end);
    let (ix, iy) = point_on_circle(cx, cy, r_in, end);
    pb.line_to(ix, iy);
    push_arc(&mut pb, cx, cy, r_in, end, start);
    pb.close();
    pb.finish()
}

fn circle_path(cx: f32, cy: f32, radius: f32) -> Option<Path> {
    if !cx.is_finite() || !cy.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.push_circle(cx, cy, radius);
    pb.finish()
}

fn draw_numeral(
    surface: &mut GlassSurface,
    fonts: &mut FontCache,
    value: usize,
    px: f32,
    cx: f32,
    cy: f32,
    color: Rgba8,
) {
    let buf = [b'0' + value.clamp(1, 9) as u8];
    let label = core::str::from_utf8(&buf).unwrap_or("1");
    let w = fonts.measure_text(FontRole::UiMedium, px, label);
    let x = cx - w * 0.5;
    let baseline = cy + px * 0.34;
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        px,
        label,
        x,
        baseline,
        color,
        None,
    );
}

pub(super) fn draw_radial_base(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
) {
    let (cx, cy) = RADIAL_CENTER_PX;
    let r_out = RADIAL_OUTER_RADIUS_PX;
    let border = Some((palette.border, BORDER_WIDTH_PX));
    if let Some(path) = circle_path(cx, cy, r_out) {
        surface.draw_base_path_fill_stroke(&path, Some(palette.panel_bg), border);
    }
    let dz = clamp_deadzone(snap.radial_deadzone_px);
    let count = sector_count(snap.monitor_count);
    for idx in 0..count {
        let Some((start, _, _)) = radial_sector_angles(idx, count) else {
            continue;
        };
        let mut pb = PathBuilder::new();
        let (x0, y0) = point_on_circle(cx, cy, dz, start);
        let (x1, y1) = point_on_circle(cx, cy, r_out, start);
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(path) = pb.finish() {
            surface.draw_base_path_fill_stroke(&path, None, border);
        }
    }
}

pub(super) fn draw_radial_foreground(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let (cx, cy) = RADIAL_CENTER_PX;
    let r_out = RADIAL_OUTER_RADIUS_PX;
    let dz = clamp_deadzone(snap.radial_deadzone_px);
    let count = sector_count(snap.monitor_count);
    for idx in 0..count {
        let Some((start, end, mid)) = radial_sector_angles(idx, count) else {
            continue;
        };
        let is_selected = snap.radial_selected == Some(idx);
        let is_current = idx == snap.current_monitor_idx;
        if let Some(path) = annular_sector_path(cx, cy, dz, r_out, start, end) {
            if is_selected {
                let stroke = Some((palette.border_hover, BORDER_WIDTH_PX));
                surface.draw_path_fill_stroke(&path, Some(palette.accent), stroke);
            } else if is_current {
                surface.draw_path_fill_stroke(&path, Some(palette.surface_hover), None);
            }
        }
        let r_mid = (dz + r_out) * 0.5;
        let (lx, ly) = point_on_circle(cx, cy, r_mid, mid);
        let label_color = if is_selected {
            palette.accent_text
        } else {
            palette.text_primary
        };
        if is_current && !is_selected {
            surface.draw_circle(lx, ly + 16.0, 3.5, palette.accent);
        }
        draw_numeral(surface, fonts, idx + 1, 26.0, lx, ly, label_color);
    }

    let Some(center) = circle_path(cx, cy, dz) else {
        return;
    };
    let border_hover = Some((palette.border_hover, BORDER_WIDTH_PX));
    if let Some(idx) = snap.radial_selected {
        let border = Some((palette.border, BORDER_WIDTH_PX));
        surface.draw_path_fill_stroke(&center, Some(palette.panel_bg), border);
        draw_numeral(surface, fonts, idx + 1, 22.0, cx, cy, palette.accent);
    } else {
        surface.draw_path_fill_stroke(&center, Some(palette.surface_muted), border_hover);
        let size = 26.0;
        let (ix, iy) = (cx - size * 0.5, cy - size * 0.5);
        surface.draw_icon(
            crate::IconId::Close,
            ix,
            iy,
            size,
            2.2,
            palette.text_secondary,
        );
    }
}
