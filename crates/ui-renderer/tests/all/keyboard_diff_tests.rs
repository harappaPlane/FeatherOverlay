use crate::common;

use common::{charcoal, premul_ok};
use domain::{
    DIRTY_RECT_MARGIN_PX, KeyDef, KeyKind, KeyVisualState, KeyboardLayout, KeyboardLayoutKind,
    KeyboardSize, ModKey,
};
use ui_renderer::{DirtyRect, FontCache, KeyboardRenderer};

fn rect_contains(rect: DirtyRect, x: u32, y: u32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

fn diff_counts(before: &[u8], after: &[u8], w: u32, h: u32, rect: DirtyRect) -> (usize, usize) {
    let (mut inside, mut outside) = (0_usize, 0_usize);
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            if before[idx..idx + 4] != after[idx..idx + 4] {
                if rect_contains(rect, x, y) {
                    inside += 1;
                } else {
                    outside += 1;
                }
            }
        }
    }
    (inside, outside)
}

fn expected_dirty(key_rect: DirtyRect, tex_w: u32, tex_h: u32) -> DirtyRect {
    let m = DIRTY_RECT_MARGIN_PX;
    let (x0, y0) = (key_rect.x.saturating_sub(m), key_rect.y.saturating_sub(m));
    let x1 = (key_rect.x + key_rect.width + m).min(tex_w);
    let y1 = (key_rect.y + key_rect.height + m).min(tex_h);
    DirtyRect::new(x0, y0, x1 - x0, y1 - y0)
}

fn subrect_bytes(px: &[u8], tex_w: u32, rect: DirtyRect) -> Vec<u8> {
    let mut out = Vec::with_capacity((rect.width * rect.height * 4) as usize);
    for y in rect.y..(rect.y + rect.height) {
        let s = ((y * tex_w + rect.x) * 4) as usize;
        out.extend_from_slice(&px[s..s + (rect.width * 4) as usize]);
    }
    out
}

fn pixel_alpha(px: &[u8], tex_w: u32, x: u32, y: u32) -> u8 {
    px[((y * tex_w + x) * 4 + 3) as usize]
}

fn find_modifier(layout: &KeyboardLayout, mod_key: ModKey) -> &KeyDef {
    layout
        .keys()
        .iter()
        .find(|k| k.kind == KeyKind::Modifier(mod_key))
        .unwrap_or_else(|| panic!("missing modifier {mod_key:?}"))
}

#[test]
fn repeated_hover_cycles_do_not_accumulate_alpha_and_restore_base() {
    let mut fonts = FontCache::new();
    let palette = charcoal();
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let _ = renderer.render_full(&palette, &mut fonts);
    let (w, h) = renderer.dimensions();
    let layout = KeyboardLayout::for_preset(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let key = &layout.keys()[0];
    let dirty_exp = expected_dirty(renderer.key_pixel_rect(key), w, h);

    let pristine = renderer.pixels_rgba_pm().to_vec();
    let base_corner_alpha = pixel_alpha(&pristine, w, dirty_exp.x, dirty_exp.y);

    for cycle in 0..10 {
        let hov = renderer
            .redraw_key(key.id, KeyVisualState::Hovered, &palette, &mut fonts)
            .expect("Normal -> Hovered must emit RenderOutput");
        assert_eq!(hov.dirty, dirty_exp);
        assert!(premul_ok(hov.pixels_rgba_pm));
        assert_eq!(
            pixel_alpha(hov.pixels_rgba_pm, w, dirty_exp.x, dirty_exp.y),
            base_corner_alpha,
            "cycle {cycle}: hover must not accumulate corner alpha"
        );
        let (inside, outside) = diff_counts(&pristine, hov.pixels_rgba_pm, w, h, dirty_exp);
        assert!(inside > 0, "cycle {cycle}: hover must repaint key");
        assert_eq!(
            outside, 0,
            "cycle {cycle}: hover must not leak outside dirty"
        );

        let norm = renderer
            .redraw_key(key.id, KeyVisualState::Normal, &palette, &mut fonts)
            .expect("Hovered -> Normal must emit RenderOutput");
        assert_eq!(norm.dirty, dirty_exp);
        assert_eq!(
            pixel_alpha(norm.pixels_rgba_pm, w, dirty_exp.x, dirty_exp.y),
            base_corner_alpha,
            "cycle {cycle}: normal must keep corner alpha"
        );
    }

    assert_eq!(renderer.pixels_rgba_pm(), pristine.as_slice());
}

#[test]
fn sticky_modifier_three_states_produce_distinct_visuals_and_indicator() {
    let mut fonts = FontCache::new();
    let palette = charcoal();
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let _ = renderer.render_full(&palette, &mut fonts);
    let (w, h) = renderer.dimensions();
    let layout = KeyboardLayout::for_preset(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let shift = find_modifier(&layout, ModKey::Shift);
    let key_rect = renderer.key_pixel_rect(shift);
    let dirty_exp = expected_dirty(key_rect, w, h);

    let normal_frame = renderer.pixels_rgba_pm().to_vec();
    let oneshot_out = renderer
        .redraw_key(shift.id, KeyVisualState::OneShot, &palette, &mut fonts)
        .expect("Normal -> OneShot must redraw");
    assert_eq!(oneshot_out.dirty, dirty_exp);
    assert!(premul_ok(oneshot_out.pixels_rgba_pm));
    let oneshot_frame = oneshot_out.pixels_rgba_pm.to_vec();

    let locked_out = renderer
        .redraw_key(shift.id, KeyVisualState::Locked, &palette, &mut fonts)
        .expect("OneShot -> Locked must redraw");
    assert_eq!(locked_out.dirty, dirty_exp);
    assert!(premul_ok(locked_out.pixels_rgba_pm));
    let locked_frame = locked_out.pixels_rgba_pm.to_vec();

    assert_ne!(normal_frame, oneshot_frame);
    assert_ne!(oneshot_frame, locked_frame);
    assert_ne!(normal_frame, locked_frame);

    // OneShot draws accent border + top-right indicator dot.
    let dot_q = DirtyRect::new(
        key_rect.x + key_rect.width * 2 / 3,
        key_rect.y,
        key_rect.width / 3,
        key_rect.height / 2,
    );
    assert_ne!(
        subrect_bytes(&normal_frame, w, dot_q),
        subrect_bytes(&oneshot_frame, w, dot_q),
        "OneShot must draw top-right indicator dot"
    );

    // Locked fills the entire key with accent + accent_text (more changed pixels than OneShot).
    let (oneshot_changed, oneshot_out_px) =
        diff_counts(&normal_frame, &oneshot_frame, w, h, dirty_exp);
    let (locked_changed, locked_out_px) =
        diff_counts(&normal_frame, &locked_frame, w, h, dirty_exp);
    assert_eq!(oneshot_out_px, 0);
    assert_eq!(locked_out_px, 0);
    assert!(
        locked_changed > oneshot_changed,
        "Locked ({locked_changed}px) must fill more area than OneShot ({oneshot_changed}px)"
    );
}

#[test]
fn redraw_key_clamps_dirty_rect_guards_out_of_range_and_skips_same_state() {
    let (mut fonts, palette) = (FontCache::new(), charcoal());
    for size in [
        KeyboardSize::Minimum,
        KeyboardSize::Compact,
        KeyboardSize::FullSize,
    ] {
        let mut r = KeyboardRenderer::new(KeyboardLayoutKind::Jis, size);
        let _ = r.render_full(&palette, &mut fonts);
        let (w, h) = r.dimensions();
        let keys = KeyboardLayout::for_preset(KeyboardLayoutKind::Jis, size).keys();

        for bad_id in [keys.len() as u8, 250] {
            let out = r.redraw_key(bad_id, KeyVisualState::Hovered, &palette, &mut fonts);
            assert!(out.is_none(), "out-of-range id={bad_id} must return None");
        }
        let (first, last) = (&keys[0], &keys[keys.len() - 1]);
        assert!(
            r.redraw_key(first.id, KeyVisualState::Normal, &palette, &mut fonts)
                .is_none()
        );

        for key in [first, last] {
            let exp = expected_dirty(r.key_pixel_rect(key), w, h);
            let out = r
                .redraw_key(key.id, KeyVisualState::Pressed, &palette, &mut fonts)
                .expect("Normal -> Pressed must redraw");
            assert_eq!(out.dirty, exp);
            assert!(out.dirty.x + out.dirty.width <= w && out.dirty.y + out.dirty.height <= h);
            let repeat = r.redraw_key(key.id, KeyVisualState::Pressed, &palette, &mut fonts);
            assert!(repeat.is_none());
        }
    }
}
