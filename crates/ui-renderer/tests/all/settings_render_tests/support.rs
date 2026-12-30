#![allow(dead_code)]

use domain::settings::{SettingsCategory, SettingsRect, visit_category_layout};
use domain::{AppConfig, AppState, Language, MonitorLayout, MonitorRect};

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 728;

macro_rules! swatch {
    ($name:literal, $panel:expr, $accent:expr) => {
        ui_renderer::ThemeSwatch {
            name: $name.into(),
            panel_rgb: $panel,
            accent_rgb: $accent,
        }
    };
}

macro_rules! builtin_swatches {
    () => {
        vec![
            ui_renderer::ThemeSwatch {
                name: "charcoal".into(),
                panel_rgb: [16, 22, 36],
                accent_rgb: [93, 202, 165],
            },
            ui_renderer::ThemeSwatch {
                name: "paper".into(),
                panel_rgb: [242, 241, 236],
                accent_rgb: [29, 138, 107],
            },
            ui_renderer::ThemeSwatch {
                name: "stone".into(),
                panel_rgb: [35, 32, 28],
                accent_rgb: [138, 184, 159],
            },
            ui_renderer::ThemeSwatch {
                name: "midnight".into(),
                panel_rgb: [11, 17, 32],
                accent_rgb: [108, 168, 255],
            },
        ]
    };
}

macro_rules! render_settings {
    ($renderer:expr, $state:expr, $swatches:expr, $blocked:expr, $palette:expr, $fonts:expr) => {{
        let state_ref: &mut domain::AppState = &mut *$state;
        state_ref.sync_settings_counts($swatches.len(), $blocked.len());
        let tiles: Vec<ui_renderer::MonitorTileInfo> = state_ref
            .monitor_layout
            .monitors
            .iter()
            .map(|m| ui_renderer::MonitorTileInfo {
                width: m.width,
                height: m.height,
                is_primary: m.is_primary,
            })
            .collect();
        let snap = ui_renderer::SettingsSnapshot {
            config: state_ref.config,
            state: state_ref.settings,
            theme_swatches: $swatches,
            blocked_apps: $blocked,
            monitors: &tiles,
        };
        let out = $renderer.render(&snap, $palette, $fonts);
        assert_eq!((out.width, out.height), (1024, 728));
        assert_eq!(out.pixels_rgba_pm.len(), (1024 * 728 * 4) as usize);
        (out.pixels_rgba_pm.to_vec(), out.dirty)
    }};
}

pub(crate) use {builtin_swatches, render_settings, swatch};

pub fn monitor_rect(index: usize) -> MonitorRect {
    MonitorRect {
        left: index as i32 * 1920,
        top: 0,
        width: if index.is_multiple_of(2) { 1920 } else { 2560 },
        height: if index.is_multiple_of(2) { 1080 } else { 1440 },
        is_primary: index == 0,
    }
}

pub fn monitors(count: usize) -> Vec<MonitorRect> {
    (0..count).map(monitor_rect).collect()
}

pub fn make_state(
    category: SettingsCategory,
    language: Language,
    monitors: &[MonitorRect],
) -> AppState {
    let mut cfg = AppConfig::default();
    cfg.ui.language = language;
    let layout = MonitorLayout::from_monitors(monitors);
    let mut state = AppState::new(cfg, layout);
    state.settings.visible = true;
    state.settings.active_category = category;
    state
}

pub fn group_rect(
    state: &AppState,
    category: SettingsCategory,
    group_index: usize,
    theme_count: usize,
    monitor_count: usize,
    blocked_count: usize,
) -> SettingsRect {
    let mut found = None;
    visit_category_layout(
        category,
        theme_count,
        monitor_count,
        blocked_count,
        &state.config,
        state.settings.scroll_offset,
        |idx, _, rect| {
            if idx == group_index {
                found = Some(rect);
            }
        },
    );
    found.expect("group index exists")
}

pub fn as_u32_rect(rect: SettingsRect) -> (u32, u32, u32, u32) {
    (
        rect.x.round() as u32,
        rect.y.round() as u32,
        rect.w.round() as u32,
        rect.h.round() as u32,
    )
}

pub fn pixel(frame: &[u8], x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * WIDTH + x) * 4) as usize;
    [frame[idx], frame[idx + 1], frame[idx + 2], frame[idx + 3]]
}

pub fn rect_is_transparent(frame: &[u8], x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    (y0..y1).all(|y| (x0..x1).all(|x| pixel(frame, x, y) == [0, 0, 0, 0]))
}

pub fn rect_has_visible(frame: &[u8], x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    (y0..y1).any(|y| (x0..x1).any(|x| pixel(frame, x, y)[3] > 0))
}

pub fn changed_in(a: &[u8], b: &[u8], rect: (u32, u32, u32, u32)) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            if pixel(a, x, y) != pixel(b, x, y) {
                changed += 1;
            }
        }
    }
    changed
}

pub fn changed_outside(a: &[u8], b: &[u8], rect: (u32, u32, u32, u32)) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let inside = x >= rx && x < rx + rw && y >= ry && y < ry + rh;
            if !inside && pixel(a, x, y) != pixel(b, x, y) {
                changed += 1;
            }
        }
    }
    changed
}
