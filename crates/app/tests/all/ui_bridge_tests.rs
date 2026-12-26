use app::{UiBridge, rgba_pm_to_bgra_region, subregion_byte_offset, subregion_row_pitch};
use domain::{
    AppConfig, AppState, MonitorLayout, MonitorRect, ThemeName, ThemePalette, UiConfig,
    WRIST_CLOCK_DIRTY_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WallClockKey,
};
use ui_renderer::{DirtyRect, WristRenderSnapshot};

const SRC_W: u32 = 6;
const SRC_H: u32 = 4;

fn distinct_rgba_pm() -> Vec<u8> {
    let mut pixels = Vec::with_capacity((SRC_W * SRC_H * 4) as usize);
    for idx in 0..(SRC_W * SRC_H) {
        let r = (idx % 16) as u8;
        let g = ((idx * 2) % 32) as u8;
        let b = ((idx * 3) % 48) as u8;
        let a = (128 + idx) as u8;
        assert!(r <= a && g <= a && b <= a);
        pixels.extend_from_slice(&[r, g, b, a]);
    }
    pixels
}

#[test]
fn rgba_pm_to_bgra_region_swizzles_exact_subregion_and_reports_pitch() {
    assert_eq!(subregion_byte_offset(1, 1, SRC_W), 28);
    assert_eq!(subregion_row_pitch(SRC_W), 24);

    let src = distinct_rgba_pm();
    let dirty = DirtyRect::new(1, 1, 3, 2);
    let mut scratch = vec![0u8; 64];
    let result = rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, dirty, &mut scratch);
    assert_eq!(result, Some((1, 1, 3, 2, 12)));

    for dy in 0..2u32 {
        for dx in 0..3u32 {
            let sx = 1 + dx;
            let sy = 1 + dy;
            let si = ((sy * SRC_W + sx) * 4) as usize;
            let di = ((dy * 3 + dx) * 4) as usize;
            let expected = [src[si + 2], src[si + 1], src[si], src[si + 3]];
            assert_eq!(
                &scratch[di..di + 4],
                &expected,
                "pixel ({sx},{sy}) swizzle mismatch"
            );
        }
    }
    assert!(
        scratch[24..].iter().all(|&b| b == 0),
        "bytes past subregion must stay untouched"
    );
}

#[test]
fn clamping_empty_and_undersized_buffers_are_safe() {
    let src = distinct_rgba_pm();

    let mut clamped_scratch = vec![0u8; 32];
    let clamped = rgba_pm_to_bgra_region(
        &src,
        SRC_W,
        SRC_H,
        DirtyRect::new(4, 2, 10, 10),
        &mut clamped_scratch,
    );
    assert_eq!(clamped, Some((4, 2, 2, 2, 8)));
    for dy in 0..2u32 {
        for dx in 0..2u32 {
            let si = (((2 + dy) * SRC_W + (4 + dx)) * 4) as usize;
            let di = ((dy * 2 + dx) * 4) as usize;
            assert_eq!(
                &clamped_scratch[di..di + 4],
                &[src[si + 2], src[si + 1], src[si], src[si + 3]]
            );
        }
    }

    let mut scratch = vec![0u8; 64];
    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, DirtyRect::new(6, 0, 1, 1), &mut scratch),
        None
    );
    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, DirtyRect::new(0, 0, 0, 1), &mut scratch),
        None
    );
    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, DirtyRect::new(0, 0, 1, 0), &mut scratch),
        None
    );

    let full = DirtyRect::new(0, 0, SRC_W, SRC_H);
    let short_src = &src[..src.len() - 1];
    assert_eq!(
        rgba_pm_to_bgra_region(short_src, SRC_W, SRC_H, full, &mut scratch),
        None
    );
    let mut tiny_scratch = vec![0u8; (SRC_W * SRC_H * 4) as usize - 1];
    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, full, &mut tiny_scratch),
        None
    );
}

#[test]
fn ui_bridge_sync_theme_tracks_generation_and_palette() {
    let ui = UiConfig::default();
    let charcoal = ThemePalette::builtin("charcoal", &ui).expect("charcoal must resolve");
    let paper = ThemePalette::builtin("paper", &ui).expect("paper must resolve");
    let midnight = ThemePalette::builtin("midnight", &ui).expect("midnight must resolve");

    let mut bridge = UiBridge::new(charcoal, 0);
    assert_eq!(bridge.active_palette(), charcoal);
    assert_eq!(bridge.last_theme_generation(), 0);
    assert!(!bridge.sync_theme(charcoal, 0));

    assert!(bridge.sync_theme(paper, 1));
    assert_eq!(bridge.active_palette(), paper);
    assert_eq!(bridge.last_theme_generation(), 1);
    assert!(!bridge.sync_theme(paper, 1));
    assert_eq!(bridge.active_palette(), paper);
    assert_eq!(bridge.last_theme_generation(), 1);

    assert!(bridge.sync_theme(midnight, 2));
    assert_eq!(bridge.active_palette(), midnight);
    assert_eq!(bridge.last_theme_generation(), 2);

    // Same generation but changed palette must also report a change.
    assert!(bridge.sync_theme(paper, 2));
    assert_eq!(bridge.active_palette(), paper);
    assert_eq!(bridge.last_theme_generation(), 2);
    assert!(!bridge.sync_theme(paper, 2));
}

#[test]
fn render_wrist_output_full_then_empty_then_clock_partial_then_theme_full() {
    let layout = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]);
    let state = AppState::new(AppConfig::default(), layout);
    let clock = WallClockKey::new(12, 21, 1, 12, 34);
    let mut snap = WristRenderSnapshot::from_state(&state, clock);
    let ui = UiConfig::default();
    let charcoal = ThemePalette::builtin("charcoal", &ui).expect("charcoal");
    let paper = ThemePalette::builtin("paper", &ui).expect("paper");
    let mut bridge = UiBridge::new(charcoal, 0);

    let full = {
        let out = bridge.render_wrist_output(&snap);
        assert_eq!((out.width, out.height), (WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT));
        assert_eq!(
            out.pixels_rgba_pm.len(),
            (WRIST_TEX_WIDTH * WRIST_TEX_HEIGHT * 4) as usize
        );
        out.dirty
    };
    assert_eq!(full, DirtyRect::full(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT));

    let same = {
        let out = bridge.render_wrist_output(&snap);
        out.dirty
    };
    assert!(same.is_empty());

    snap.clock = WallClockKey::new(12, 21, 1, 12, 35);
    let partial = {
        let out = bridge.render_wrist_output(&snap);
        out.dirty
    };
    assert_eq!(partial, DirtyRect::from_tuple(WRIST_CLOCK_DIRTY_RECT));

    assert!(bridge.sync_theme(paper, 1));
    snap.theme_name = ThemeName::from("paper").expect("paper");
    let themed = {
        let out = bridge.render_wrist_output(&snap);
        out.dirty
    };
    assert_eq!(themed, DirtyRect::full(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT));

    assert!(!bridge.sync_theme(paper, 1));
    let cached = {
        let out = bridge.render_wrist_output(&snap);
        out.dirty
    };
    assert!(cached.is_empty());
}
