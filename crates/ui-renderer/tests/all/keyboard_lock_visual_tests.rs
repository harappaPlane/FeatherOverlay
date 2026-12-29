use crate::common;

use common::{charcoal, premul_ok};
use domain::{
    DIRTY_RECT_MARGIN_PX, KeyKind, KeyVisualState, KeyboardLayout, KeyboardLayoutKind,
    KeyboardSize, LockKey, Rgba8,
};
use ui_renderer::{DirtyRect, FontCache, KeyboardRenderer};

const PRESETS: [(KeyboardLayoutKind, KeyboardSize); 4] = [
    (KeyboardLayoutKind::Us, KeyboardSize::Compact),
    (KeyboardLayoutKind::Jis, KeyboardSize::Compact),
    (KeyboardLayoutKind::Us, KeyboardSize::FullSize),
    (KeyboardLayoutKind::Jis, KeyboardSize::FullSize),
];

fn expected_dirty(key_rect: DirtyRect, tex_w: u32, tex_h: u32) -> DirtyRect {
    let m = DIRTY_RECT_MARGIN_PX;
    let x0 = key_rect.x.saturating_sub(m);
    let y0 = key_rect.y.saturating_sub(m);
    let x1 = (key_rect.x + key_rect.width + m).min(tex_w);
    let y1 = (key_rect.y + key_rect.height + m).min(tex_h);
    DirtyRect::new(x0, y0, x1 - x0, y1 - y0)
}

fn subrect_bytes(px: &[u8], tex_w: u32, rect: DirtyRect) -> Vec<u8> {
    let mut out = Vec::with_capacity((rect.width * rect.height * 4) as usize);
    for y in rect.y..rect.y + rect.height {
        let start = ((y * tex_w + rect.x) * 4) as usize;
        out.extend_from_slice(&px[start..start + (rect.width * 4) as usize]);
    }
    out
}

fn px_at(px: &[u8], tex_w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * tex_w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn premul(color: Rgba8) -> [u8; 4] {
    let a = u32::from(color.a());
    let scale = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
    [
        scale(color.r()),
        scale(color.g()),
        scale(color.b()),
        color.a(),
    ]
}

fn close_px(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    (0..4).all(|i| a[i].abs_diff(b[i]) <= tol)
}

fn count_close_in(px: &[u8], tex_w: u32, area: DirtyRect, target: [u8; 4], tol: u8) -> usize {
    let mut count = 0;
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            if close_px(px_at(px, tex_w, x, y), target, tol) {
                count += 1;
            }
        }
    }
    count
}

fn accent_border_strip(rect: DirtyRect) -> DirtyRect {
    let inset = 8_u32;
    DirtyRect::new(
        rect.x + inset,
        rect.y,
        rect.width.saturating_sub(inset * 2),
        5,
    )
}

fn oneshot_dot_box(rect: DirtyRect) -> DirtyRect {
    DirtyRect::new(rect.x + rect.width.saturating_sub(12), rect.y + 4, 8, 8)
}

#[test]
fn toggle_active_lock_keys_differ_from_normal_and_oneshot_without_dot() {
    let palette = charcoal();
    let accent = premul(palette.accent);
    let mut fonts = FontCache::new();
    let mut seen_locks = [false; 3];
    let mut checked_keys = 0_u32;
    let mut accent_border_hits = 0_u32;
    let mut oneshot_dot_hits = 0_u32;

    for (kind, size) in PRESETS {
        let layout = KeyboardLayout::for_preset(kind, size);
        let mut renderer = KeyboardRenderer::new(kind, size);
        let _ = renderer.render_full(&palette, &mut fonts);
        let (w, h) = renderer.dimensions();

        for key in layout
            .keys()
            .iter()
            .filter(|k| matches!(k.kind, KeyKind::Lock(_)))
        {
            let KeyKind::Lock(lock) = key.kind else {
                unreachable!("filtered to lock keys")
            };
            match lock {
                LockKey::CapsLock => seen_locks[0] = true,
                LockKey::NumLock => seen_locks[1] = true,
                LockKey::ScrollLock => seen_locks[2] = true,
            }
            let rect = renderer.key_pixel_rect(key);
            let dirty = expected_dirty(rect, w, h);
            let normal = renderer.pixels_rgba_pm().to_vec();

            let toggle_out = renderer
                .redraw_key(key.id, KeyVisualState::ToggleActive, &palette, &mut fonts)
                .unwrap_or_else(|| {
                    panic!(
                        "{kind:?}/{size:?} {} Normal->ToggleActive must redraw",
                        key.label
                    )
                });
            assert_eq!(toggle_out.dirty, dirty);
            assert!(premul_ok(toggle_out.pixels_rgba_pm));
            let toggle = toggle_out.pixels_rgba_pm.to_vec();

            let oneshot_out = renderer
                .redraw_key(key.id, KeyVisualState::OneShot, &palette, &mut fonts)
                .expect("ToggleActive -> OneShot must redraw");
            assert_eq!(oneshot_out.dirty, dirty);
            assert!(premul_ok(oneshot_out.pixels_rgba_pm));
            let oneshot = oneshot_out.pixels_rgba_pm.to_vec();

            let restored_out = renderer
                .redraw_key(key.id, KeyVisualState::Normal, &palette, &mut fonts)
                .expect("OneShot -> Normal must redraw");
            assert_eq!(restored_out.dirty, dirty);
            assert_eq!(
                restored_out.pixels_rgba_pm,
                normal.as_slice(),
                "{kind:?}/{size:?} {} Normal restore mismatch",
                key.label
            );

            let normal_key = subrect_bytes(&normal, w, rect);
            let toggle_key = subrect_bytes(&toggle, w, rect);
            let oneshot_key = subrect_bytes(&oneshot, w, rect);
            assert_ne!(
                toggle_key, normal_key,
                "{kind:?}/{size:?} {} ToggleActive must differ from Normal",
                key.label
            );
            assert_ne!(
                toggle_key, oneshot_key,
                "{kind:?}/{size:?} {} ToggleActive must differ from OneShot",
                key.label
            );
            assert!(
                count_close_in(&toggle, w, accent_border_strip(rect), accent, 30) > 0,
                "{kind:?}/{size:?} {} ToggleActive accent border missing",
                key.label
            );
            assert_eq!(
                count_close_in(&toggle, w, oneshot_dot_box(rect), accent, 30),
                0,
                "{kind:?}/{size:?} {} ToggleActive must not draw OneShot dot",
                key.label
            );
            assert!(
                count_close_in(&oneshot, w, oneshot_dot_box(rect), accent, 30) > 0,
                "{kind:?}/{size:?} {} OneShot dot missing",
                key.label
            );

            checked_keys += 1;
            accent_border_hits += 1;
            oneshot_dot_hits += 1;
        }
    }
    assert_eq!(
        seen_locks, [true; 3],
        "Caps, NUM LK, and SCRLK lock keys must all be exercised"
    );
    assert_eq!(
        checked_keys, 10,
        "all lock keys across presets must be checked"
    );
    assert!(accent_border_hits > 0 && oneshot_dot_hits > 0);
}
