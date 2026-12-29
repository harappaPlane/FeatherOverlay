use crate::common::palette_with;
use domain::{
    BAR4_MONITOR_BUTTON_PX, DESKTOP_BAR_TEX_WIDTH, DesktopBarAction, Language, Rgba8,
    bar_button_px_rect_for, upper_plate_px_rect,
};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache};

fn snap(
    count: usize,
    current: usize,
    locked: bool,
    settings_open: bool,
    hovered: Option<DesktopBarAction>,
    pressed: Option<DesktopBarAction>,
) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked,
        settings_open,
        current_monitor_idx: current,
        monitor_count: count,
        fps: 30,
        opacity_percent: 100,
        hovered,
        pressed,
        language: Language::Ja,
        radial_open: false,
        radial_selected: None,
        radial_deadzone_px: 56,
    }
}

fn px(buf: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * DESKTOP_BAR_TEX_WIDTH + x) * 4) as usize;
    [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
}

fn premul(c: Rgba8) -> [u8; 4] {
    let a = u32::from(c.a());
    let scale = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
    [scale(c.r()), scale(c.g()), scale(c.b()), c.a()]
}

fn region_bytes(buf: &[u8], (x, y, w, h): (u32, u32, u32, u32)) -> Vec<[u8; 4]> {
    let mut out = Vec::with_capacity((w * h) as usize);
    for ry in y..y + h {
        for rx in x..x + w {
            out.push(px(buf, rx, ry));
        }
    }
    out
}

fn render(s: &DesktopBarRenderSnapshot, pal: &domain::ThemePalette) -> Vec<u8> {
    let mut r = DesktopBarRenderer::new();
    let mut f = FontCache::new();
    r.render(s, pal, &mut f).pixels_rgba_pm.to_vec()
}

#[test]
fn settings_button_renders_all_states_for_single_and_multi_monitor() {
    let pal = palette_with("charcoal", false, 1.0);
    let accent = premul(pal.accent);
    for count in [1_usize, 3] {
        let rect = bar_button_px_rect_for(DesktopBarAction::ToggleSettings, count).unwrap();
        let plate = upper_plate_px_rect(count);
        let normal = render(&snap(count, 0, false, false, None, None), &pal);
        let hover = render(
            &snap(
                count,
                0,
                false,
                false,
                Some(DesktopBarAction::ToggleSettings),
                None,
            ),
            &pal,
        );
        let open = render(&snap(count, 0, false, true, None, None), &pal);
        let locked = render(&snap(count, 0, true, false, None, None), &pal);
        // Inside plate gap differs from button fill/icon.
        let n_reg = region_bytes(&normal, rect);
        assert!(n_reg.iter().any(|&p| p != px(&normal, plate.0 + 4, 40)));
        assert_ne!(n_reg, region_bytes(&hover, rect));
        assert_ne!(n_reg, region_bytes(&locked, rect));
        assert!(
            region_bytes(&open, rect)
                .iter()
                .any(|&p| (0..4).all(|i| p[i].abs_diff(accent[i]) <= 3)),
            "open settings button must draw accent fill"
        );
    }
}

#[test]
fn monitor_button_draws_icon_numeral_and_clamps_out_of_range_index() {
    let pal = palette_with("charcoal", false, 1.0);
    let rect = BAR4_MONITOR_BUTTON_PX;
    let screen = (262, 37, 24, 18);
    let m0 = render(&snap(4, 0, false, false, None, None), &pal);
    let m1 = render(&snap(4, 1, false, false, None, None), &pal);
    let m7 = render(&snap(8, 7, false, false, None, None), &pal);
    let m99 = render(&snap(8, 99, false, false, None, None), &pal);
    let locked = render(&snap(4, 0, true, false, None, None), &pal);
    let hover = render(
        &snap(
            4,
            0,
            false,
            false,
            Some(DesktopBarAction::MonitorSwitch),
            None,
        ),
        &pal,
    );
    let press = render(
        &snap(
            4,
            0,
            false,
            false,
            Some(DesktopBarAction::MonitorSwitch),
            Some(DesktopBarAction::MonitorSwitch),
        ),
        &pal,
    );
    assert_ne!(region_bytes(&m0, screen), region_bytes(&m1, screen));
    assert_eq!(region_bytes(&m7, rect), region_bytes(&m99, rect));
    assert_ne!(region_bytes(&m0, rect), region_bytes(&locked, rect));
    assert_ne!(region_bytes(&m0, rect), region_bytes(&hover, rect));
    assert_ne!(region_bytes(&hover, rect), region_bytes(&press, rect));
}

#[test]
fn locked_settings_hover_diff_is_empty() {
    let pal = palette_with("charcoal", false, 1.0);
    let mut r = DesktopBarRenderer::new();
    let mut f = FontCache::new();
    let base = snap(3, 0, true, false, None, None);
    let _ = r.render(&base, &pal, &mut f);
    let hovered = snap(
        3,
        0,
        true,
        false,
        Some(DesktopBarAction::ToggleSettings),
        None,
    );
    let out = r.render(&hovered, &pal, &mut f);
    assert_eq!(out.dirty, DirtyRect::default());
}
