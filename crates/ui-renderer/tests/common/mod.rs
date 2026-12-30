#![allow(dead_code)]

pub mod foreground_support;
pub mod frame_support;
pub mod wrist_support;

use domain::{PANEL_RADIUS_PX, ThemePalette, UiConfig};
use ui_renderer::{DirtyRect, GlassSurface, IconId, PathCmd, RectF};

pub const W: u32 = 256;
pub const H: u32 = 160;
pub const PANEL: RectF = RectF::new(8.0, 8.0, 240.0, 144.0);

pub fn premul_ok(px: &[u8]) -> bool {
    px.len().is_multiple_of(4)
        && px
            .as_chunks::<4>()
            .0
            .iter()
            .all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3])
}

pub fn drawn(px: &[u8]) -> bool {
    px.as_chunks::<4>().0.iter().any(|c| c[3] > 0)
}

pub fn charcoal() -> ThemePalette {
    ThemePalette::builtin("charcoal", &UiConfig::default()).expect("charcoal")
}

pub fn palette_with(name: &str, reduce: bool, border_strength: f32) -> ThemePalette {
    let ui = UiConfig {
        reduce_transparency: reduce,
        panel_opacity: 1.0,
        border_strength,
        ..UiConfig::default()
    };
    ThemePalette::builtin(name, &ui).expect("theme")
}

pub fn panel_surface(pal: &ThemePalette, rect: RectF) -> GlassSurface {
    let mut s = GlassSurface::new(W, H).expect("surface");
    s.clear_base();
    s.draw_base_glass_panel(rect, PANEL_RADIUS_PX, pal);
    s.reset_work_from_base();
    s
}

pub fn full_output(s: &GlassSurface) -> Vec<u8> {
    s.output(DirtyRect::full(s.width(), s.height()))
        .pixels_rgba_pm
        .to_vec()
}

pub fn check_cmd(cmd: PathCmd, icon: IconId) {
    let pairs = |coords: &[f32]| {
        for p in coords.as_chunks::<2>().0 {
            let ok = (0.0..=24.0).contains(&p[0]) && (0.0..=24.0).contains(&p[1]);
            assert!(ok, "{icon:?} path point outside 0..=24");
        }
    };
    match cmd {
        PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) => pairs(&[x, y]),
        PathCmd::QuadTo(x1, y1, x2, y2) => pairs(&[x1, y1, x2, y2]),
        PathCmd::CubicTo(x1, y1, x2, y2, x3, y3) => pairs(&[x1, y1, x2, y2, x3, y3]),
        PathCmd::Close => {}
    }
}
