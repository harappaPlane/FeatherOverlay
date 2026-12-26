use domain::{
    KeyKind, KeyVisualState, KeyboardLayout, KeyboardLayoutKind, KeyboardSize, ModKey, ThemePalette,
};
use ui_renderer::{DirtyRect, FontCache, KeyboardRenderer};

use crate::common::{palette_with, premul_ok};
use crate::partial_redraw_walk_tests::{Lcg, changed_outside};

fn modifier_slot(key: ModKey) -> usize {
    match key {
        ModKey::Shift => 0,
        ModKey::Ctrl => 1,
        ModKey::Alt => 2,
        ModKey::Win => 3,
    }
}

fn target_states(
    layout: &KeyboardLayout,
    hovered: Option<usize>,
    pressed: Option<usize>,
    modifiers: [u8; 4],
) -> Vec<KeyVisualState> {
    layout
        .keys()
        .iter()
        .enumerate()
        .map(|(idx, key)| {
            if pressed == Some(idx) {
                KeyVisualState::Pressed
            } else if hovered == Some(idx) {
                KeyVisualState::Hovered
            } else if let KeyKind::Modifier(m) = key.kind {
                match modifiers[modifier_slot(m)] {
                    0 => KeyVisualState::Normal,
                    1 => KeyVisualState::OneShot,
                    _ => KeyVisualState::Locked,
                }
            } else {
                KeyVisualState::Normal
            }
        })
        .collect()
}

fn apply_states(
    renderer: &mut KeyboardRenderer,
    layout: &KeyboardLayout,
    current: &mut [KeyVisualState],
    target: &[KeyVisualState],
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> usize {
    let (w, h) = renderer.dimensions();
    let full = DirtyRect::full(w, h);
    let mut partial_hits = 0usize;
    for (idx, (&want, have)) in target.iter().zip(current.iter_mut()).enumerate() {
        if *have == want {
            continue;
        }
        let key = &layout.keys()[idx];
        let before = renderer.pixels_rgba_pm().to_vec();
        let out = renderer
            .redraw_key(key.id, want, palette, fonts)
            .expect("changed key state must emit output");
        let (dirty, after) = (out.dirty, out.pixels_rgba_pm.to_vec());
        assert!(
            premul_ok(&after),
            "key {} -> {want:?}: premultiplied",
            key.id
        );
        assert_eq!(
            changed_outside(&before, &after, w, h, dirty),
            0,
            "key {} -> {want:?}: changed outside {dirty:?}",
            key.id
        );
        if !dirty.is_empty() && dirty != full {
            partial_hits += 1;
        }
        *have = want;
    }
    partial_hits
}

#[test]
fn keyboard_random_walk_matches_full_redraw_and_confines_changes_to_dirty() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut rng = Lcg::new(0xCAFE_F00D_1357_2468);
    let (mut kind, mut size) = (KeyboardLayoutKind::Jis, KeyboardSize::Compact);
    let mut incremental = KeyboardRenderer::new(kind, size);
    let _ = incremental.render_full(&palette, &mut fonts);
    let mut current =
        vec![KeyVisualState::Normal; KeyboardLayout::for_preset(kind, size).keys().len()];
    let mut partial_hits = 0usize;

    for step in 0..36 {
        let next_kind = rng.pick(&[KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us]);
        let next_size = rng.pick(&[
            KeyboardSize::Minimum,
            KeyboardSize::Compact,
            KeyboardSize::FullSize,
        ]);
        let next_layout = KeyboardLayout::for_preset(next_kind, next_size);
        let key_count = next_layout.keys().len();
        let hovered = if rng.bool() {
            Some(rng.below(key_count))
        } else {
            None
        };
        let pressed = if rng.bool() {
            Some(rng.below(key_count))
        } else {
            None
        };
        let modifiers = [
            rng.below(3) as u8,
            rng.below(3) as u8,
            rng.below(3) as u8,
            rng.below(3) as u8,
        ];
        let target = target_states(&next_layout, hovered, pressed, modifiers);
        if (next_kind, next_size) != (kind, size) {
            {
                let out = incremental.set_layout(next_kind, next_size, &palette, &mut fonts);
                assert!(
                    premul_ok(out.pixels_rgba_pm),
                    "keyboard step {step}: set_layout premul"
                );
            }
            kind = next_kind;
            size = next_size;
            current = vec![KeyVisualState::Normal; key_count];
        }
        partial_hits += apply_states(
            &mut incremental,
            &next_layout,
            &mut current,
            &target,
            &palette,
            &mut fonts,
        );
        let frame = incremental.pixels_rgba_pm().to_vec();
        assert!(premul_ok(&frame), "keyboard step {step}: premultiplied");

        let mut reference = KeyboardRenderer::new(next_kind, next_size);
        let _ = reference.render_full(&palette, &mut fonts);
        let mut fresh_states = vec![KeyVisualState::Normal; key_count];
        let _ = apply_states(
            &mut reference,
            &next_layout,
            &mut fresh_states,
            &target,
            &palette,
            &mut fonts,
        );
        assert_eq!(
            frame.as_slice(),
            reference.pixels_rgba_pm(),
            "keyboard step {step}: incremental != full"
        );
    }
    assert!(partial_hits > 0, "keyboard partial dirty never fired");
}
