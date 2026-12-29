#![allow(dead_code)]

use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DeviceBattery, Language, ThemePalette,
};
use ui_renderer::{
    DesktopBarRenderSnapshot, DesktopBarRenderer, FontCache, WristRenderSnapshot, WristRenderer,
};

use super::wrist_support::render_frame;

pub fn present_battery() -> DeviceBattery {
    DeviceBattery {
        present: true,
        level: 0.80,
        is_charging: false,
    }
}

pub fn bar_snapshot(language: Language, opacity_percent: u8) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: false,
        settings_open: true,
        current_monitor_idx: 0,
        monitor_count: 3,
        fps: 60,
        opacity_percent,
        hovered: None,
        pressed: None,
        language,
        radial_open: false,
        radial_selected: None,
        radial_deadzone_px: domain::RADIAL_DEADZONE_DEFAULT_PX,
    }
}

pub fn render_bar(
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let mut renderer = DesktopBarRenderer::new();
    let out = renderer.render(snap, palette, fonts);
    assert_eq!(
        out.pixels_rgba_pm.len(),
        (DESKTOP_BAR_TEX_WIDTH * DESKTOP_BAR_TEX_HEIGHT * 4) as usize
    );
    out.pixels_rgba_pm.to_vec()
}

pub fn bar_changed_in(a: &[u8], b: &[u8], rect: (u32, u32, u32, u32)) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            let i = ((y * DESKTOP_BAR_TEX_WIDTH + x) * 4) as usize;
            if a[i..i + 4] != b[i..i + 4] {
                changed += 1;
            }
        }
    }
    changed
}

pub fn render_wrist_fresh(
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let mut renderer = WristRenderer::new();
    render_frame(&mut renderer, snap, palette, fonts).0
}
