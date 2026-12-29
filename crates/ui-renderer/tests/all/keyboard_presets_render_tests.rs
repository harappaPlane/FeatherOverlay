use crate::common;

use common::{charcoal, drawn, premul_ok};
use domain::{KeyboardLayout, KeyboardLayoutKind, KeyboardSize};
use ui_renderer::{DirtyRect, FontCache, KeyboardRenderer};

const PRESETS: [(KeyboardLayoutKind, KeyboardSize, (u32, u32)); 6] = [
    (KeyboardLayoutKind::Jis, KeyboardSize::Minimum, (1120, 424)),
    (KeyboardLayoutKind::Jis, KeyboardSize::Compact, (1184, 424)),
    (KeyboardLayoutKind::Jis, KeyboardSize::FullSize, (1464, 424)),
    (KeyboardLayoutKind::Us, KeyboardSize::Minimum, (1120, 424)),
    (KeyboardLayoutKind::Us, KeyboardSize::Compact, (1184, 424)),
    (KeyboardLayoutKind::Us, KeyboardSize::FullSize, (1464, 424)),
];

#[test]
fn all_six_presets_render_clean_at_xsoverlay_dimensions() {
    let palette = charcoal();
    let mut fonts = FontCache::new();
    let mut rendered = 0_u32;

    for (kind, size, (w, h)) in PRESETS {
        let layout = KeyboardLayout::for_preset(kind, size);
        assert_eq!(layout.spec().dimensions(), (w, h), "{kind:?}/{size:?}");
        assert!(!layout.keys().is_empty(), "{kind:?}/{size:?} has no keys");

        let mut renderer = KeyboardRenderer::new(kind, size);
        assert_eq!(renderer.dimensions(), (w, h));
        assert_eq!(renderer.layout_kind(), kind);
        assert_eq!(renderer.keyboard_size(), size);

        let out = renderer.render_full(&palette, &mut fonts);
        assert_eq!((out.width, out.height), (w, h), "{kind:?}/{size:?}");
        assert_eq!(out.dirty, DirtyRect::full(w, h));
        assert_eq!(out.pixels_rgba_pm.len(), (w * h * 4) as usize);
        assert!(drawn(out.pixels_rgba_pm), "{kind:?}/{size:?} blank frame");
        assert!(
            premul_ok(out.pixels_rgba_pm),
            "{kind:?}/{size:?} not premultiplied"
        );

        for key in layout.keys() {
            let rect = renderer.key_pixel_rect(key);
            assert!(
                rect.width > 0 && rect.height > 0,
                "key {} produced empty rect",
                key.id
            );
            assert!(
                rect.x < w && rect.y < h,
                "key {} origin out of bounds",
                key.id
            );
            assert!(
                rect.x + rect.width <= w,
                "key {} overflows texture width",
                key.id
            );
            assert!(
                rect.y + rect.height <= h,
                "key {} overflows texture height",
                key.id
            );
        }
        rendered += 1;
    }
    assert_eq!(rendered, 6, "all six presets must render");
}

#[test]
fn set_layout_cycles_all_six_presets_with_clean_buffers() {
    let palette = charcoal();
    let mut fonts = FontCache::new();
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let mut switched = 0_u32;

    for (kind, size, (w, h)) in PRESETS {
        let out = renderer.set_layout(kind, size, &palette, &mut fonts);
        assert_eq!((out.width, out.height), (w, h), "{kind:?}/{size:?}");
        assert_eq!(out.dirty, DirtyRect::full(w, h));
        assert_eq!(out.pixels_rgba_pm.len(), (w * h * 4) as usize);
        assert!(drawn(out.pixels_rgba_pm), "{kind:?}/{size:?} blank frame");
        assert!(
            premul_ok(out.pixels_rgba_pm),
            "{kind:?}/{size:?} not premultiplied"
        );
        assert_eq!(renderer.layout_kind(), kind);
        assert_eq!(renderer.keyboard_size(), size);
        assert_eq!(renderer.dimensions(), (w, h));
        assert_eq!(renderer.pixels_rgba_pm().len(), (w * h * 4) as usize);
        switched += 1;
    }
    assert_eq!(switched, 6, "set_layout must visit every preset");
}

#[test]
fn same_size_jis_and_us_outputs_are_visibly_distinct() {
    let palette = charcoal();
    let mut fonts = FontCache::new();
    let sizes = [
        (KeyboardSize::Minimum, (1120, 424)),
        (KeyboardSize::Compact, (1184, 424)),
        (KeyboardSize::FullSize, (1464, 424)),
    ];
    for (size, (w, h)) in sizes {
        let mut jis = KeyboardRenderer::new(KeyboardLayoutKind::Jis, size);
        let mut us = KeyboardRenderer::new(KeyboardLayoutKind::Us, size);
        let jis_out = jis.render_full(&palette, &mut fonts);
        assert_eq!((jis_out.width, jis_out.height), (w, h));
        let jis_px = jis_out.pixels_rgba_pm.to_vec();
        let us_out = us.render_full(&palette, &mut fonts);
        assert_eq!((us_out.width, us_out.height), (w, h));
        assert_ne!(
            jis_px.as_slice(),
            us_out.pixels_rgba_pm,
            "{size:?} JIS and US frames must differ"
        );
    }
}
