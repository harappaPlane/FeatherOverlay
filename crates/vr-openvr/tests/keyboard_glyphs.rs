use domain::{KeyDef, KeyboardLayout, KeyboardLayoutKind};
use vr_openvr::keyboard_glyphs::{display_label, glyph_rows};
use vr_openvr::{KEYBOARD_TEX_WIDTH, KeyboardRenderer};

fn key_pixels(renderer: &KeyboardRenderer, key: &KeyDef) -> Vec<u8> {
    let rect = KeyboardRenderer::key_pixel_rect(key);
    let src = renderer.bgra_bytes();
    let w = KEYBOARD_TEX_WIDTH as usize;
    let mut out = Vec::with_capacity((rect.width * rect.height * 4) as usize);
    for y in rect.y..(rect.y + rect.height) {
        let start = ((y as usize) * w + rect.x as usize) * 4;
        out.extend_from_slice(&src[start..start + (rect.width as usize) * 4]);
    }
    out
}

fn find_key<'a>(layout: &'a KeyboardLayout, label: &str) -> &'a KeyDef {
    layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key with label {label:?}"))
}

#[test]
fn same_length_and_special_keys_render_distinct_bitmap_glyphs() {
    let jis_layout = KeyboardLayout::for_kind(KeyboardLayoutKind::Jis);
    let us_layout = KeyboardLayout::for_kind(KeyboardLayoutKind::Us);
    let jis = KeyboardRenderer::new(KeyboardLayoutKind::Jis);
    let us = KeyboardRenderer::new(KeyboardLayoutKind::Us);

    // Same-length letters and digits must produce distinct keycap pixel data.
    assert_ne!(
        key_pixels(&us, find_key(&us_layout, "a")),
        key_pixels(&us, find_key(&us_layout, "s"))
    );
    assert_ne!(
        key_pixels(&us, find_key(&us_layout, "1")),
        key_pixels(&us, find_key(&us_layout, "2"))
    );

    // All four arrow keys must render pairwise distinct glyphs.
    let arrows: Vec<Vec<u8>> = ["↑", "↓", "←", "→"]
        .iter()
        .map(|lbl| key_pixels(&jis, find_key(&jis_layout, lbl)))
        .collect();
    for i in 0..arrows.len() {
        for j in (i + 1)..arrows.len() {
            assert_ne!(arrows[i], arrows[j], "arrow keys {i} and {j} must differ");
        }
    }

    // JIS special keys map to distinct bitmap-renderable labels and distinct pixels.
    let jis_specials = [
        ("半/全", "IME"),
        ("無変換", "MHEN"),
        ("変換", "HENK"),
        ("かな", "KANA"),
    ];
    for &(raw, mapped) in &jis_specials {
        assert_eq!(display_label(raw), mapped);
    }
    assert_ne!(
        key_pixels(&jis, find_key(&jis_layout, "無変換")),
        key_pixels(&jis, find_key(&jis_layout, "変換"))
    );
    assert_ne!(
        key_pixels(&jis, find_key(&jis_layout, "半/全")),
        key_pixels(&jis, find_key(&jis_layout, "1"))
    );

    // Every character across all JIS and US key labels must resolve to a defined non-fallback glyph.
    let fallback = glyph_rows('\u{FFFD}');
    for layout in [&jis_layout, &us_layout] {
        for key in layout.keys() {
            for raw in [key.label, key.shift_label] {
                for ch in display_label(raw).chars() {
                    assert_ne!(
                        glyph_rows(ch),
                        fallback,
                        "key {:?} char {ch:?} unexpectedly fell back to box glyph",
                        key.label
                    );
                }
            }
        }
    }
}
