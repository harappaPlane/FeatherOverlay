use crate::common;

use common::{charcoal, check_cmd, drawn, premul_ok};
use domain::{KeyDef, KeyKind, KeyboardLayout, KeyboardLayoutKind, KeyboardSize};
use ui_renderer::{
    ALL_ICONS, DirtyRect, FontCache, IconId, KeyboardRenderer, PathCmd, icon_commands,
};

const PRESETS: [(KeyboardLayoutKind, KeyboardSize); 6] = [
    (KeyboardLayoutKind::Jis, KeyboardSize::Minimum),
    (KeyboardLayoutKind::Jis, KeyboardSize::Compact),
    (KeyboardLayoutKind::Jis, KeyboardSize::FullSize),
    (KeyboardLayoutKind::Us, KeyboardSize::Minimum),
    (KeyboardLayoutKind::Us, KeyboardSize::Compact),
    (KeyboardLayoutKind::Us, KeyboardSize::FullSize),
];

fn find_kind(layout: &KeyboardLayout, kind: KeyKind) -> &KeyDef {
    layout
        .keys()
        .iter()
        .find(|key| key.kind == kind)
        .unwrap_or_else(|| panic!("missing key kind {kind:?}"))
}

fn px_at(px: &[u8], tex_w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * tex_w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn inner_rect(rect: DirtyRect) -> DirtyRect {
    let inset = 7_u32;
    assert!(
        rect.width > inset * 2 && rect.height > inset * 2,
        "key rect {rect:?} too small for icon inspection"
    );
    DirtyRect::new(
        rect.x + inset,
        rect.y + inset,
        rect.width - inset * 2,
        rect.height - inset * 2,
    )
}

fn differing_icon_pixels(px: &[u8], tex_w: u32, rect: DirtyRect) -> usize {
    let area = inner_rect(rect);
    let mut pixels = Vec::with_capacity((area.width * area.height) as usize);
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            pixels.push(px_at(px, tex_w, x, y));
        }
    }

    let mut counts: Vec<([u8; 4], usize)> = Vec::new();
    for &pixel in &pixels {
        if let Some(entry) = counts.iter_mut().find(|(color, _)| *color == pixel) {
            entry.1 += 1;
        } else {
            counts.push((pixel, 1));
        }
    }
    let background = counts
        .iter()
        .max_by_key(|(_, count)| *count)
        .map(|(color, _)| *color)
        .unwrap_or([0; 4]);
    pixels
        .iter()
        .filter(|pixel| (0..4).any(|i| pixel[i].abs_diff(background[i]) > 16))
        .count()
}

#[test]
fn icon_ids_for_keyboard_keys_are_registered_with_non_empty_paths() {
    let required = [IconId::Copy, IconId::Paste, IconId::Menu];
    for icon in required {
        assert!(
            ALL_ICONS.contains(&icon),
            "{icon:?} must be part of ALL_ICONS"
        );
        let commands = icon_commands(icon);
        assert!(
            !commands.is_empty(),
            "{icon:?} path commands must be non-empty"
        );
        assert!(
            commands
                .iter()
                .any(|command| !matches!(command, PathCmd::Close)),
            "{icon:?} needs real drawing commands"
        );
        for &command in commands {
            check_cmd(command, icon);
        }
    }
}

#[test]
fn vector_icon_keys_render_non_empty_pixels_inside_their_key_rects() {
    let palette = charcoal();
    let mut fonts = FontCache::new();
    let mut checked = 0_u32;

    for (kind, size) in PRESETS {
        let layout = KeyboardLayout::for_preset(kind, size);
        let mut renderer = KeyboardRenderer::new(kind, size);
        let out = renderer.render_full(&palette, &mut fonts);
        assert!(drawn(out.pixels_rgba_pm));
        assert!(premul_ok(out.pixels_rgba_pm));
        let frame = out.pixels_rgba_pm.to_vec();
        let width = out.width;

        for (key_kind, name) in [
            (KeyKind::CloseKeyboard, "CloseKeyboard"),
            (KeyKind::ShortcutCopy, "ShortcutCopy"),
            (KeyKind::ShortcutPaste, "ShortcutPaste"),
        ] {
            let key = find_kind(&layout, key_kind);
            let rect = renderer.key_pixel_rect(key);
            let differing = differing_icon_pixels(&frame, width, rect);
            assert!(
                differing >= 4,
                "{kind:?}/{size:?} {name} rendered only {differing} icon pixels"
            );
            checked += 1;
        }

        if kind == KeyboardLayoutKind::Us {
            let menu = layout
                .keys()
                .iter()
                .find(|key| key.scancode == 0x5D && key.extended)
                .unwrap_or_else(|| panic!("{kind:?}/{size:?} missing extended Menu key"));
            let rect = renderer.key_pixel_rect(menu);
            let differing = differing_icon_pixels(&frame, width, rect);
            assert!(
                differing >= 4,
                "{kind:?}/{size:?} Menu rendered only {differing} icon pixels"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 21, "all vector icon keys must be exercised");
}
