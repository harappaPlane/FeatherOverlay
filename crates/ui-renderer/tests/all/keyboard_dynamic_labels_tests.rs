use crate::common;

use common::{charcoal, premul_ok};
use domain::{KeyDef, KeyboardLayout, KeyboardLayoutKind, KeyboardLockStates, KeyboardSize};
use ui_renderer::{DirtyRect, FontCache, KeyboardRenderer};

const PRESETS: [(KeyboardLayoutKind, KeyboardSize); 6] = [
    (KeyboardLayoutKind::Jis, KeyboardSize::Minimum),
    (KeyboardLayoutKind::Jis, KeyboardSize::Compact),
    (KeyboardLayoutKind::Jis, KeyboardSize::FullSize),
    (KeyboardLayoutKind::Us, KeyboardSize::Minimum),
    (KeyboardLayoutKind::Us, KeyboardSize::Compact),
    (KeyboardLayoutKind::Us, KeyboardSize::FullSize),
];

const COMBOS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

fn find_label<'a>(layout: &'a KeyboardLayout, label: &str) -> &'a KeyDef {
    layout
        .keys()
        .iter()
        .find(|key| key.label == label)
        .unwrap_or_else(|| panic!("missing key {label:?}"))
}

fn extract(px: &[u8], tex_w: u32, rect: DirtyRect) -> Vec<u8> {
    let mut out = Vec::with_capacity((rect.width * rect.height * 4) as usize);
    for y in rect.y..rect.y + rect.height {
        let start = ((y * tex_w + rect.x) * 4) as usize;
        out.extend_from_slice(&px[start..start + (rect.width * 4) as usize]);
    }
    out
}

fn label_pixels(
    renderer: &KeyboardRenderer,
    px: &[u8],
    layout: &KeyboardLayout,
    label: &str,
) -> Vec<u8> {
    let rect = renderer.key_pixel_rect(find_label(layout, label));
    extract(px, renderer.dimensions().0, rect)
}

#[test]
fn shift_and_caps_dynamically_drive_alpha_and_number_labels() {
    let palette = charcoal();
    let mut fonts = FontCache::new();
    let mut preset_count = 0_u32;
    let mut combo_count = 0_u32;

    for (kind, size) in PRESETS {
        let layout = KeyboardLayout::for_preset(kind, size);
        let mut renderer = KeyboardRenderer::new(kind, size);
        let mut alpha_frames = Vec::new();
        let mut number_frames = Vec::new();

        for (shift, caps) in COMBOS {
            renderer.set_visual_modifiers(shift, caps, KeyboardLockStates::default());
            {
                let out = renderer.render_full(&palette, &mut fonts);
                assert!(
                    premul_ok(out.pixels_rgba_pm),
                    "{kind:?}/{size:?} shift={shift} caps={caps} premul"
                );
            }
            let px = renderer.pixels_rgba_pm();
            alpha_frames.push(label_pixels(&renderer, px, &layout, "a"));
            number_frames.push(label_pixels(&renderer, px, &layout, "1"));
            combo_count += 1;
        }

        // COMBOS: 0=(false,false) 1=(true,false) 2=(false,true) 3=(true,true)
        assert_ne!(
            alpha_frames[0], alpha_frames[1],
            "{kind:?}/{size:?} shift must change a/A"
        );
        assert_eq!(
            alpha_frames[2], alpha_frames[1],
            "{kind:?}/{size:?} caps alone must render uppercase A"
        );
        assert_eq!(
            alpha_frames[3], alpha_frames[0],
            "{kind:?}/{size:?} shift+caps must render lowercase a"
        );
        assert_ne!(
            number_frames[0], number_frames[1],
            "{kind:?}/{size:?} shift must change 1/!"
        );
        assert_eq!(
            number_frames[2], number_frames[0],
            "{kind:?}/{size:?} caps alone must not change 1"
        );
        assert_eq!(
            number_frames[3], number_frames[1],
            "{kind:?}/{size:?} shift+caps must keep !"
        );
        preset_count += 1;
    }
    assert_eq!(preset_count, 6, "all presets must be exercised");
    assert_eq!(
        combo_count, 24,
        "all modifier combinations must be exercised"
    );
}

#[test]
fn modifier_state_changes_are_reversible_across_repeated_ticks() {
    let palette = charcoal();
    let mut fonts = FontCache::new();
    let layout = KeyboardLayout::for_preset(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Us, KeyboardSize::Compact);
    let locks = KeyboardLockStates::default();

    renderer.set_visual_modifiers(false, false, locks);
    let _ = renderer.render_full(&palette, &mut fonts);
    let base_alpha = label_pixels(&renderer, renderer.pixels_rgba_pm(), &layout, "a");

    let mut toggled = 0_u32;
    for tick in 0..8 {
        let (shift, caps) = match tick % 4 {
            0 => (true, false),
            1 => (false, true),
            2 => (true, true),
            _ => (false, false),
        };
        renderer.set_visual_modifiers(shift, caps, locks);
        {
            let out = renderer.render_full(&palette, &mut fonts);
            assert!(
                premul_ok(out.pixels_rgba_pm),
                "tick {tick} not premultiplied"
            );
        }
        let alpha = label_pixels(&renderer, renderer.pixels_rgba_pm(), &layout, "a");
        if tick % 4 == 0 || tick % 4 == 1 {
            assert_ne!(alpha, base_alpha, "tick {tick} must be uppercase");
        } else {
            assert_eq!(alpha, base_alpha, "tick {tick} must be lowercase");
        }
        toggled += 1;
    }
    assert_eq!(toggled, 8, "all repeated ticks must be checked");
}
