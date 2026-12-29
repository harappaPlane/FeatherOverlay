use crate::common::palette_with;
use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, Language, RADIAL_CENTER_PX,
    RADIAL_OUTER_RADIUS_PX, Rgba8, radial_sector_angles,
};
use ui_renderer::{DesktopBarRenderSnapshot, DesktopBarRenderer, FontCache};

const W: u32 = DESKTOP_BAR_TEX_WIDTH;
const H: u32 = DESKTOP_BAR_TEX_HEIGHT;

fn radial_snap(
    count: usize,
    current: usize,
    selected: Option<usize>,
    deadzone: u32,
) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: false,
        settings_open: false,
        current_monitor_idx: current,
        monitor_count: count,
        fps: 30,
        opacity_percent: 100,
        hovered: None,
        pressed: None,
        language: Language::Ja,
        radial_open: true,
        radial_selected: selected,
        radial_deadzone_px: deadzone,
    }
}

fn px(buf: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
}

fn premul(c: Rgba8) -> [u8; 4] {
    let a = u32::from(c.a());
    let scale = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
    [scale(c.r()), scale(c.g()), scale(c.b()), c.a()]
}

fn close_px(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    (0..4).all(|i| a[i].abs_diff(b[i]) <= tol)
}

fn polar_px(theta: f32, r: f32) -> (u32, u32) {
    let x = (RADIAL_CENTER_PX.0 + r * theta.sin()).round() as u32;
    let y = (RADIAL_CENTER_PX.1 - r * theta.cos()).round() as u32;
    (x, y)
}

fn box_has_color(buf: &[u8], cx: u32, cy: u32, half: u32, target: [u8; 4], tol: u8) -> bool {
    (cy.saturating_sub(half)..=(cy + half).min(H - 1)).any(|y| {
        (cx.saturating_sub(half)..=(cx + half).min(W - 1))
            .any(|x| close_px(px(buf, x, y), target, tol))
    })
}

fn render_buf(snap: &DesktopBarRenderSnapshot, pal: &domain::ThemePalette) -> Vec<u8> {
    let mut r = DesktopBarRenderer::new();
    let mut fonts = FontCache::new();
    r.render(snap, pal, &mut fonts).pixels_rgba_pm.to_vec()
}

#[test]
fn radial_base_ring_and_outside_transparency_match_panel_bg() {
    let pal = palette_with("charcoal", false, 1.0);
    let buf = render_buf(&radial_snap(4, 0, None, 56), &pal);
    let bg = premul(pal.panel_bg);
    // Away from numeral in unselected non-current sector 2 (6 o'clock, outer band).
    assert!(close_px(px(&buf, 320, 392), bg, 3));
    assert_eq!(px(&buf, 320, 56)[3], 0);
    assert_eq!(px(&buf, 504, 240)[3], 0);
    assert_eq!(px(&buf, 320, 424)[3], 0);
    assert!(px(&buf, 320, (240.0 - RADIAL_OUTER_RADIUS_PX) as u32)[3] > 0);
}

#[test]
fn radial_selected_sector_arc_fills_accent_for_2_3_and_4_monitors() {
    let pal = palette_with("charcoal", false, 1.0);
    let accent = premul(pal.accent);
    for (count, sel) in [(2, 0), (2, 1), (3, 0), (4, 0)] {
        let buf = render_buf(&radial_snap(count, 1, Some(sel), 56), &pal);
        let (_s, _e, mid) = radial_sector_angles(sel, count).unwrap();
        let other = (sel + 1) % count;
        let (_os, _oe, omid) = radial_sector_angles(other, count).unwrap();
        for d in [-0.35_f32, 0.0, 0.35] {
            let (ox, oy) = polar_px(mid + d, 158.0);
            let (ix, iy) = polar_px(mid + d, 72.0);
            assert!(
                close_px(px(&buf, ox, oy), accent, 4),
                "count={count} sel={sel} d={d} outer ({ox},{oy})={:?} != {accent:?}",
                px(&buf, ox, oy)
            );
            assert!(
                close_px(px(&buf, ix, iy), accent, 4),
                "count={count} sel={sel} d={d} inner ({ix},{iy})={:?} != {accent:?}",
                px(&buf, ix, iy)
            );
        }
        let (nx, ny) = polar_px(omid, 158.0);
        assert!(!close_px(px(&buf, nx, ny), accent, 4));
    }
}

#[test]
fn radial_current_dot_numerals_and_deadzone_center_symbols() {
    let pal = palette_with("charcoal", false, 1.0);
    let bg = premul(pal.panel_bg);
    let accent = premul(pal.accent);
    let text = premul(pal.text_primary);

    let buf_none = render_buf(&radial_snap(4, 1, None, 56), &pal);
    // Current monitor sector 1 differs from unselected sector 2 background.
    let (s1x, s1y) = polar_px(std::f32::consts::FRAC_PI_2, 158.0);
    let (s2x, s2y) = polar_px(std::f32::consts::PI, 158.0);
    assert_ne!(px(&buf_none, s1x, s1y), px(&buf_none, s2x, s2y));
    assert!(close_px(px(&buf_none, s2x, s2y), bg, 3));

    // Active dot sits below current numeral center (r_mid = 116).
    let (l1x, l1y) = polar_px(std::f32::consts::FRAC_PI_2, 116.0);
    let (l2x, l2y) = polar_px(std::f32::consts::PI, 116.0);
    assert!(box_has_color(&buf_none, l1x, l1y + 16, 4, accent, 8));
    assert!(!box_has_color(&buf_none, l2x, l2y + 16, 4, accent, 8));

    // Unselected numeral drawn in text_primary centered at polar midpoint.
    assert!(box_has_color(&buf_none, l2x, l2y, 12, text, 25));

    // Deadzone cancel icon (Close) renders centered over the muted inner disc (composited alpha).
    let dz_bg = px(&buf_none, 320, 200);
    assert!(
        (226..=254).any(|y| {
            (306..=334).any(|x| {
                let p = px(&buf_none, x, y);
                p[3] > dz_bg[3].saturating_add(40) && !close_px(p, dz_bg, 40)
            })
        }),
        "expected Close icon pixels composited above deadzone background {dz_bg:?}"
    );
    assert!(!box_has_color(&buf_none, 320, 240, 14, accent, 15));

    // Deadzone target numeral uses accent when selected == Some(2).
    let buf_sel = render_buf(&radial_snap(4, 1, Some(2), 56), &pal);
    assert!(box_has_color(&buf_sel, 320, 240, 12, accent, 35));
}
