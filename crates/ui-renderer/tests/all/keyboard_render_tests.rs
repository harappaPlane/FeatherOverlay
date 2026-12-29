use crate::common;

use common::{charcoal, drawn, palette_with, premul_ok};
use domain::{KeyDef, KeyVisualState, KeyboardLayout, KeyboardLayoutKind, KeyboardSize};
use ui_renderer::{DirtyRect, FontCache, KeyboardRenderer};

const THEMES: [&str; 4] = ["charcoal", "paper", "stone", "midnight"];
const SIZES: [(KeyboardSize, (u32, u32)); 3] = [
    (KeyboardSize::Minimum, (1120, 424)),
    (KeyboardSize::Compact, (1184, 424)),
    (KeyboardSize::FullSize, (1464, 424)),
];

fn find_key<'a>(layout: &'a KeyboardLayout, label: &str) -> &'a KeyDef {
    layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key {label:?}"))
}

fn key_pixels(renderer: &KeyboardRenderer, key: &KeyDef) -> Vec<u8> {
    let rect = renderer.key_pixel_rect(key);
    let (w, _) = renderer.dimensions();
    let src = renderer.pixels_rgba_pm();
    let mut out = Vec::with_capacity((rect.width * rect.height * 4) as usize);
    for y in rect.y..(rect.y + rect.height) {
        let start = ((y * w + rect.x) * 4) as usize;
        out.extend_from_slice(&src[start..start + (rect.width * 4) as usize]);
    }
    out
}

#[test]
fn four_themes_reduce_transparency_and_three_sizes_render_smoke() {
    let mut fonts = FontCache::new();
    let mut rendered_count = 0_u32;

    for (size, (expected_w, expected_h)) in SIZES {
        let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Jis, size);
        assert_eq!(renderer.dimensions(), (expected_w, expected_h));
        assert_eq!(renderer.keyboard_size(), size);

        let mut charcoal_normal = Vec::new();
        let mut charcoal_reduced = Vec::new();
        let mut paper_normal = Vec::new();

        for theme in THEMES {
            for reduce in [false, true] {
                let palette = palette_with(theme, reduce, 1.0);
                let out = renderer.render_full(&palette, &mut fonts);
                assert_eq!((out.width, out.height), (expected_w, expected_h));
                assert_eq!(out.dirty, DirtyRect::full(expected_w, expected_h));
                assert_eq!(
                    out.pixels_rgba_pm.len(),
                    (expected_w * expected_h * 4) as usize
                );
                assert!(
                    drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm),
                    "{theme} reduce={reduce} size={size:?}"
                );
                if theme == "charcoal" && !reduce {
                    charcoal_normal = out.pixels_rgba_pm.to_vec();
                } else if theme == "charcoal" && reduce {
                    charcoal_reduced = out.pixels_rgba_pm.to_vec();
                } else if theme == "paper" && !reduce {
                    paper_normal = out.pixels_rgba_pm.to_vec();
                }
                rendered_count += 1;
            }
        }
        assert_ne!(charcoal_normal, paper_normal, "{size:?} themes must differ");
        assert_ne!(
            charcoal_normal, charcoal_reduced,
            "{size:?} reduce_transparency must change pixels"
        );
    }
    assert_eq!(rendered_count, 24);
}

#[test]
fn set_layout_switches_dimensions_buffer_len_and_resets_key_states() {
    let mut fonts = FontCache::new();
    let palette = charcoal();
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Jis, KeyboardSize::Compact);
    let _ = renderer.render_full(&palette, &mut fonts);
    assert_eq!(renderer.dimensions(), (1184, 424));
    assert_eq!(renderer.pixels_rgba_pm().len(), 1184 * 424 * 4);

    let first_id =
        KeyboardLayout::for_preset(KeyboardLayoutKind::Jis, KeyboardSize::Compact).keys()[0].id;
    assert!(
        renderer
            .redraw_key(first_id, KeyVisualState::Locked, &palette, &mut fonts)
            .is_some()
    );
    assert_eq!(renderer.key_state(first_id), KeyVisualState::Locked);

    let transitions = [
        (KeyboardLayoutKind::Us, KeyboardSize::FullSize, (1464, 424)),
        (KeyboardLayoutKind::Jis, KeyboardSize::Minimum, (1120, 424)),
        (KeyboardLayoutKind::Us, KeyboardSize::Compact, (1184, 424)),
    ];
    for (kind, size, (w, h)) in transitions {
        let out = renderer.set_layout(kind, size, &palette, &mut fonts);
        assert_eq!((out.width, out.height), (w, h));
        assert_eq!(out.dirty, DirtyRect::full(w, h));
        assert_eq!(out.pixels_rgba_pm.len(), (w * h * 4) as usize);
        assert!(drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm));
        assert_eq!(renderer.layout_kind(), kind);
        assert_eq!(renderer.keyboard_size(), size);
        assert_eq!(renderer.dimensions(), (w, h));
        assert_eq!(renderer.pixels_rgba_pm().len(), (w * h * 4) as usize);
        assert_eq!(renderer.key_state(first_id), KeyVisualState::Normal);
    }
}

#[test]
fn same_length_arrows_win_and_jis_special_keys_render_distinct_glyphs() {
    let mut fonts = FontCache::new();
    let palette = charcoal();

    let jis_layout = KeyboardLayout::for_preset(KeyboardLayoutKind::Jis, KeyboardSize::Compact);
    let us_layout = KeyboardLayout::for_preset(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let mut jis = KeyboardRenderer::new(KeyboardLayoutKind::Jis, KeyboardSize::Compact);
    let mut us = KeyboardRenderer::new(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let _ = jis.render_full(&palette, &mut fonts);
    let _ = us.render_full(&palette, &mut fonts);

    assert_ne!(jis.pixels_rgba_pm(), us.pixels_rgba_pm());
    assert_ne!(
        key_pixels(&us, find_key(&us_layout, "a")),
        key_pixels(&us, find_key(&us_layout, "s"))
    );
    assert_ne!(
        key_pixels(&us, find_key(&us_layout, "1")),
        key_pixels(&us, find_key(&us_layout, "2"))
    );

    let arrows: Vec<Vec<u8>> = ["↑", "↓", "←", "→"]
        .iter()
        .map(|lbl| key_pixels(&jis, find_key(&jis_layout, lbl)))
        .collect();
    for i in 0..arrows.len() {
        for j in (i + 1)..arrows.len() {
            assert_ne!(arrows[i], arrows[j], "arrow keys {i} and {j} must differ");
        }
    }

    assert!(drawn(&key_pixels(&us, find_key(&us_layout, "Win"))));
    assert_ne!(
        key_pixels(&jis, find_key(&jis_layout, "無変換")),
        key_pixels(&jis, find_key(&jis_layout, "変換"))
    );
    assert_ne!(
        key_pixels(&jis, find_key(&jis_layout, "半/全")),
        key_pixels(&jis, find_key(&jis_layout, "1"))
    );
}
