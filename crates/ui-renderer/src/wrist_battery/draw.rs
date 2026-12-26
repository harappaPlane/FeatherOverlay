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
    let mut label_buf = StackStr::<16>::new();
    let label = text::device_label(slot, snap.language, &mut label_buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        20.0,
        label,
        x + 16.0,
        y + 36.0,
        palette.text_primary,
        None,
    );
    let color = text::battery_color(bat, palette);
    surface.draw_circle(x + 26.0, y + 82.0, 7.0, color);
    let percent = domain::normalize_battery(bat).1;
    let mut pct_buf = StackStr::<8>::new();
    let pct_text = text::format_percent(percent, &mut pct_buf);
    if bat.is_charging {
        surface.draw_icon(
            IconId::Bolt,
            x + 40.0,
            y + 68.0,
            22.0,
            2.0,
            palette.charging,
        );
        surface.draw_text(
            fonts,
            FontRole::UiMedium,
            28.0,
            pct_text,
            x + 68.0,
            y + 91.0,
            palette.text_primary,
            None,
        );
    } else {
        surface.draw_text(
            fonts,
            FontRole::UiMedium,
            28.0,
            pct_text,
            x + 42.0,
            y + 91.0,
            palette.text_primary,
            None,
        );
    }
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
