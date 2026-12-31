use domain::{ThemePalette, WRIST_BATTERY_VISIBLE_ROWS};

use crate::wrist::text::{self, StackStr};
use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::WristBatteryRenderSnapshot;
const GRID_X: [f32; 2] = [20.0, 212.0];
const GRID_Y: [f32; 3] = [18.0, 152.0, 286.0];
const TILE_WIDTH: f32 = 176.0;
const TILE_HEIGHT: f32 = 120.0;
const TILE_RADIUS: f32 = 18.0;
const SCROLL_X: f32 = 406.0;
const SCROLL_Y: f32 = 18.0;
const SCROLL_WIDTH: f32 = 6.0;
const SCROLL_HEIGHT: f32 = 388.0;
const RING_CENTER_X: f32 = 50.0;
const RING_CENTER_Y: f32 = 60.0;
const RING_RADIUS: f32 = 33.0;
const RING_STROKE: f32 = 6.5;
const RING_START_DEG: f32 = 126.0;
const RING_SWEEP_DEG: f32 = 288.0;
const RING_TRACK_ALPHA: f32 = 0.14;
const DEVICE_ICON_SIZE: f32 = 37.0;
const DEVICE_ICON_STROKE: f32 = 1.54;
const BOLT_SIZE: f32 = 16.0;
const BOLT_STROKE: f32 = 1.8;
const BOLT_CENTER_Y: f32 = 92.0;
const TEXT_X: f32 = 100.0;
const NAME_FONT_PX: f32 = 16.0;
const NAME_BASELINE_Y: f32 = 52.0;
const PCT_FONT_PX: f32 = 22.0;
const PCT_BASELINE_Y: f32 = 80.0;
pub(super) fn draw_grid(
    surface: &mut GlassSurface,
    snap: &WristBatteryRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let mut slots = [0usize; domain::MAX_TRACKED_DEVICES];
    let mut count = 0usize;
    for (slot, bat) in snap.batteries.iter().enumerate() {
        if bat.present {
            slots[count] = slot;
            count += 1;
        }
    }
    let total_rows = count.div_ceil(2);
    let start = snap.scroll_row.saturating_mul(2);
    for (row, &tile_y) in GRID_Y.iter().enumerate() {
        for (col, &tile_x) in GRID_X.iter().enumerate() {
            let idx = start + row * 2 + col;
            if idx >= count {
                continue;
            }
            draw_tile(surface, snap, slots[idx], palette, fonts, tile_x, tile_y);
        }
    }
    if total_rows > WRIST_BATTERY_VISIBLE_ROWS {
        draw_scrollbar(surface, palette, total_rows, snap.scroll_row);
    }
}
fn draw_tile(
    surface: &mut GlassSurface,
    snap: &WristBatteryRenderSnapshot,
    slot: usize,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    x: f32,
    y: f32,
) {
    let bat = snap.batteries[slot];
    surface.draw_rounded_rect(
        RectF::new(x, y, TILE_WIDTH, TILE_HEIGHT),
        TILE_RADIUS,
        palette.surface,
        Some((palette.border, 1.0)),
    );
    let (cx, cy) = (x + RING_CENTER_X, y + RING_CENTER_Y);
    if let Some(track) = build_arc_path(cx, cy, RING_RADIUS, RING_START_DEG, RING_SWEEP_DEG) {
        let color = text::with_alpha(palette.text_primary, RING_TRACK_ALPHA);
        surface.draw_path_fill_stroke(&track, None, Some((color, RING_STROKE)));
    }
    let (_, percent, is_charging) = domain::normalize_battery(bat);
    if percent > 0 {
        let sweep = RING_SWEEP_DEG * (f32::from(percent) / 100.0);
        if let Some(progress) = build_arc_path(cx, cy, RING_RADIUS, RING_START_DEG, sweep) {
            let color = text::battery_color(bat, palette);
            surface.draw_path_fill_stroke(&progress, None, Some((color, RING_STROKE)));
        }
    }
    surface.draw_icon(
        device_icon(slot),
        cx - DEVICE_ICON_SIZE * 0.5,
        cy - DEVICE_ICON_SIZE * 0.5,
        DEVICE_ICON_SIZE,
        DEVICE_ICON_STROKE,
        palette.text_primary,
    );
    if is_charging {
        surface.draw_icon(
            IconId::Bolt,
            cx - BOLT_SIZE * 0.5,
            y + BOLT_CENTER_Y - BOLT_SIZE * 0.5,
            BOLT_SIZE,
            BOLT_STROKE,
            palette.charging,
        );
    }
    let text_x = x + TEXT_X;
    let mut label_buf = StackStr::<16>::new();
    let label = text::device_label(slot, snap.language, &mut label_buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        NAME_FONT_PX,
        label,
        text_x,
        y + NAME_BASELINE_Y,
        palette.text_secondary,
        None,
    );
    let mut pct_buf = StackStr::<8>::new();
    let pct_text = text::format_percent(percent, &mut pct_buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        PCT_FONT_PX,
        pct_text,
        text_x,
        y + PCT_BASELINE_Y,
        palette.text_primary,
        None,
    );
}
fn device_icon(slot: usize) -> IconId {
    match slot {
        0 => IconId::Hmd,
        1 => IconId::ControllerLeft,
        2 => IconId::ControllerRight,
        _ => IconId::Tracker,
    }
}

fn build_arc_path(
    cx: f32,
    cy: f32,
    radius: f32,
    start_deg: f32,
    sweep_deg: f32,
) -> Option<tiny_skia::Path> {
    let finite = cx.is_finite() && cy.is_finite() && radius.is_finite();
    let finite = finite && start_deg.is_finite() && sweep_deg.is_finite();
    if !finite || radius <= 0.0 || sweep_deg <= 0.0 {
        return None;
    }
    let steps = ((sweep_deg / 90.0).ceil() as usize).max(1);
    let start_rad = start_deg.to_radians();
    let step_rad = sweep_deg.to_radians() / steps as f32;
    let k = (4.0 / 3.0) * (step_rad * 0.25).tan();
    let point = |a: f32| (cx + radius * a.cos(), cy + radius * a.sin());
    let tangent = |a: f32| (-radius * k * a.sin(), radius * k * a.cos());
    let mut pb = tiny_skia::PathBuilder::new();
    let (sx, sy) = point(start_rad);
    pb.move_to(sx, sy);
    for i in 0..steps {
        let a0 = start_rad + step_rad * i as f32;
        let a1 = a0 + step_rad;
        let (p0x, p0y) = point(a0);
        let (p3x, p3y) = point(a1);
        let (t0x, t0y) = tangent(a0);
        let (t1x, t1y) = tangent(a1);
        pb.cubic_to(p0x + t0x, p0y + t0y, p3x - t1x, p3y - t1y, p3x, p3y);
    }
    pb.finish()
}
fn draw_scrollbar(
    surface: &mut GlassSurface,
    palette: &ThemePalette,
    total_rows: usize,
    scroll_row: usize,
) {
    surface.draw_pill(
        RectF::new(SCROLL_X, SCROLL_Y, SCROLL_WIDTH, SCROLL_HEIGHT),
        palette.surface_muted,
    );
    let visible = WRIST_BATTERY_VISIBLE_ROWS as f32;
    let total = total_rows as f32;
    let thumb_h = (SCROLL_HEIGHT * visible / total).clamp(24.0, SCROLL_HEIGHT);
    let max_scroll = total_rows.saturating_sub(WRIST_BATTERY_VISIBLE_ROWS);
    let ratio = if max_scroll == 0 {
        0.0
    } else {
        (scroll_row.min(max_scroll) as f32 / max_scroll as f32).clamp(0.0, 1.0)
    };
    let thumb_y = SCROLL_Y + (SCROLL_HEIGHT - thumb_h) * ratio;
    surface.draw_pill(
        RectF::new(SCROLL_X, thumb_y, SCROLL_WIDTH, thumb_h),
        palette.accent,
    );
}
