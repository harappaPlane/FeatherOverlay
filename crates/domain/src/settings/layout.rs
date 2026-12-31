use super::schema::{ALL_SETTINGS_CATEGORIES, SettingsCategory};

/// Rectangle in settings panel texture pixels (`1024 x 728`, top-left origin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingsRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl SettingsRect {
    #[must_use]
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub const SETTINGS_CONTENT_VIEWPORT: SettingsRect = SettingsRect {
    x: 224.0,
    y: 84.0,
    w: 800.0,
    h: 576.0,
};
pub const SETTINGS_CONTENT_PAD_X: f32 = 28.0;
pub const SETTINGS_CONTENT_WIDTH: f32 = 744.0;
pub const SETTINGS_ROW_HEIGHT: f32 = 52.0;
pub const SETTINGS_CARD_RADIUS: f32 = 15.0;
pub const SETTINGS_GROUP_GAP: f32 = 18.0;
pub const SETTINGS_FOOTER_HEIGHT: f32 = 28.0;
pub const SETTINGS_RESET_BTN_HEIGHT: f32 = 44.0;

pub const SETTINGS_CONTENT_PAD_TOP: f32 = 20.0;
pub const SETTINGS_CONTENT_PAD_BOTTOM: f32 = 20.0;
pub const SETTINGS_CARD_PAD_X: f32 = 20.0;
pub const SETTINGS_CARD_INNER_X: f32 = SETTINGS_CONTENT_X + SETTINGS_CARD_PAD_X;
pub const SETTINGS_CARD_INNER_WIDTH: f32 = SETTINGS_CONTENT_WIDTH - 2.0 * SETTINGS_CARD_PAD_X;
pub const SETTINGS_CARD_PAD_Y: f32 = 14.0;
pub const SETTINGS_CARD_TITLE_HEIGHT: f32 = 44.0;
pub const SETTINGS_TILE_GAP: f32 = 12.0;
pub const SETTINGS_THEME_TILE_HEIGHT: f32 = 58.0;
pub const SETTINGS_MONITOR_TILE_HEIGHT: f32 = 68.0;
pub const SETTINGS_RESET_BUTTON_WIDTH: f32 = 200.0;
pub const SETTINGS_CONTENT_X: f32 = 252.0;
pub const SETTINGS_SEGMENT_WIDTH: f32 = 72.0;
pub const SETTINGS_SEGMENT_GAP: f32 = 4.0;
pub const SETTINGS_SLIDER_WIDTH: f32 = 280.0;

fn grid_tile_width(cols: usize) -> f32 {
    let cols = cols.max(1) as f32;
    (SETTINGS_CARD_INNER_WIDTH - (cols - 1.0) * SETTINGS_TILE_GAP) / cols
}

#[must_use]
pub fn sidebar_category_rect(cat: SettingsCategory) -> SettingsRect {
    let idx = ALL_SETTINGS_CATEGORIES
        .iter()
        .position(|&c| c == cat)
        .unwrap_or(0);
    SettingsRect {
        x: 12.0,
        y: 96.0 + idx as f32 * 50.0,
        w: 200.0,
        h: 44.0,
    }
}

#[must_use]
pub fn theme_grid_metrics(theme_count: usize) -> (usize, usize) {
    (3, theme_count.div_ceil(3).max(1))
}

#[must_use]
pub fn theme_tile_rect(index: usize, top_y: f32) -> SettingsRect {
    let (cols, _) = theme_grid_metrics(index + 1);
    let tile_w = grid_tile_width(cols);
    let col = index % 3;
    let row = index / 3;
    let step = SETTINGS_THEME_TILE_HEIGHT + SETTINGS_TILE_GAP;
    SettingsRect {
        x: SETTINGS_CARD_INNER_X + col as f32 * (tile_w + SETTINGS_TILE_GAP),
        y: top_y + row as f32 * step,
        w: tile_w,
        h: SETTINGS_THEME_TILE_HEIGHT,
    }
}

#[must_use]
pub const fn monitor_grid_metrics(monitor_count: usize) -> (usize, usize) {
    if monitor_count <= 3 { (3, 1) } else { (4, 2) }
}

#[must_use]
pub fn monitor_tile_rect(index: usize, monitor_count: usize, top_y: f32) -> SettingsRect {
    let (cols, _) = monitor_grid_metrics(monitor_count);
    let tile_w = grid_tile_width(cols);
    let col = index % cols;
    let row = index / cols;
    let step = SETTINGS_MONITOR_TILE_HEIGHT + SETTINGS_TILE_GAP;
    SettingsRect {
        x: SETTINGS_CARD_INNER_X + col as f32 * (tile_w + SETTINGS_TILE_GAP),
        y: top_y + row as f32 * step,
        w: tile_w,
        h: SETTINGS_MONITOR_TILE_HEIGHT,
    }
}

#[must_use]
pub fn switch_rect(row: SettingsRect) -> SettingsRect {
    const W: f32 = 52.0;
    const H: f32 = 28.0;
    SettingsRect {
        x: row.x + row.w - W,
        y: row.y + (row.h - H) * 0.5,
        w: W,
        h: H,
    }
}

#[must_use]
pub fn slider_track_rect(row: SettingsRect) -> SettingsRect {
    const H: f32 = 6.0;
    SettingsRect {
        x: row.x + row.w - SETTINGS_SLIDER_WIDTH,
        y: row.y + (row.h - H) * 0.5,
        w: SETTINGS_SLIDER_WIDTH,
        h: H,
    }
}

#[must_use]
pub fn slider_hit_rect(row: SettingsRect) -> SettingsRect {
    let track = slider_track_rect(row);
    SettingsRect {
        x: track.x - 12.0,
        y: row.y + 8.0,
        w: track.w + 24.0,
        h: row.h - 16.0,
    }
}

#[must_use]
pub fn segment_group_rect(row: SettingsRect, count: u8) -> SettingsRect {
    let n = f32::from(count.max(1));
    let w = n * SETTINGS_SEGMENT_WIDTH + (n - 1.0) * SETTINGS_SEGMENT_GAP;
    const H: f32 = 32.0;
    SettingsRect {
        x: row.x + row.w - w,
        y: row.y + (row.h - H) * 0.5,
        w,
        h: H,
    }
}

#[must_use]
pub fn segment_option_rect(row: SettingsRect, count: u8, idx: u8) -> SettingsRect {
    let group = segment_group_rect(row, count);
    let idx = idx.min(count.saturating_sub(1));
    SettingsRect {
        x: group.x + f32::from(idx) * (SETTINGS_SEGMENT_WIDTH + SETTINGS_SEGMENT_GAP),
        y: group.y,
        w: SETTINGS_SEGMENT_WIDTH,
        h: group.h,
    }
}

#[must_use]
pub fn blocked_app_unblock_rect(row: SettingsRect) -> SettingsRect {
    const W: f32 = 132.0;
    const H: f32 = 32.0;
    SettingsRect {
        x: row.x + row.w - W,
        y: row.y + (row.h - H) * 0.5,
        w: W,
        h: H,
    }
}

#[must_use]
pub fn group_tiles_top(group_rect: SettingsRect) -> f32 {
    group_rect.y + SETTINGS_CARD_PAD_Y + SETTINGS_CARD_TITLE_HEIGHT
}

#[must_use]
pub fn setting_row_rect(group_rect: SettingsRect, row_index: usize) -> SettingsRect {
    SettingsRect {
        x: group_rect.x + SETTINGS_CARD_PAD_X,
        y: group_tiles_top(group_rect) + row_index as f32 * SETTINGS_ROW_HEIGHT,
        w: group_rect.w - 2.0 * SETTINGS_CARD_PAD_X,
        h: SETTINGS_ROW_HEIGHT,
    }
}
