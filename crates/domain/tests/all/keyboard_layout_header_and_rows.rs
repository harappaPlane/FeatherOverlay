use domain::{
    KEYBOARD_HEADER_HEIGHT_PX, KeyDef, KeyKind, KeyboardLayout, KeyboardLayoutKind, KeyboardSize,
    LayoutSpec, LockKey,
};

const KINDS: [KeyboardLayoutKind; 2] = [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us];
const SIZES: [KeyboardSize; 3] = [
    KeyboardSize::Minimum,
    KeyboardSize::Compact,
    KeyboardSize::FullSize,
];

fn key_copy(layout: &KeyboardLayout, label: &str) -> KeyDef {
    *layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key {label:?}"))
}

fn key_with_kind(layout: &KeyboardLayout, kind: KeyKind) -> Option<KeyDef> {
    layout.keys().iter().copied().find(|k| k.kind == kind)
}

#[test]
fn all_six_presets_have_six_body_rows_with_f_row_inside_bounds() {
    assert_eq!(KEYBOARD_HEADER_HEIGHT_PX, 40.0);
    for kind in KINDS {
        for size in SIZES {
            let layout = KeyboardLayout::for_preset(kind, size);
            let spec = LayoutSpec::for_preset(kind, size);
            let height = spec.height_px as f32;
            let body_top = (12.0 + KEYBOARD_HEADER_HEIGHT_PX) / height;
            let body_bottom = (height - 12.0) / height;

            let mut row_tops = Vec::new();
            for key in layout.keys() {
                if key.kind == KeyKind::CloseKeyboard {
                    continue;
                }
                assert!(
                    key.v_min >= body_top - 1e-4 && key.v_max <= body_bottom + 1e-4,
                    "{kind:?}/{size:?} key {:?} outside body rows: v=[{}, {}]",
                    key.label,
                    key.v_min,
                    key.v_max
                );
                row_tops.push(key.v_min);
            }
            row_tops.sort_by(f32::total_cmp);
            row_tops.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            assert_eq!(
                row_tops.len(),
                6,
                "{kind:?}/{size:?} must have exactly 6 key rows, got {row_tops:?}"
            );

            let row_zero = row_tops[0];
            let esc = key_copy(&layout, "Esc");
            assert!(
                (esc.v_min - row_zero).abs() < 1e-4,
                "{kind:?}/{size:?} Esc row"
            );
            for n in 1..=12 {
                let label = format!("F{n}");
                let fkey = key_copy(&layout, &label);
                assert!(
                    (fkey.v_min - row_zero).abs() < 1e-4,
                    "{kind:?}/{size:?} {label} must be in Row 0"
                );
            }
        }
    }
}

#[test]
fn header_close_button_is_top_right_inside_header_strip() {
    let header_limit = (12.0 + KEYBOARD_HEADER_HEIGHT_PX) / 424.0;
    for kind in KINDS {
        for size in SIZES {
            let layout = KeyboardLayout::for_preset(kind, size);
            let closes: Vec<_> = layout
                .keys()
                .iter()
                .filter(|k| k.kind == KeyKind::CloseKeyboard)
                .collect();
            assert_eq!(closes.len(), 1, "{kind:?}/{size:?} needs one close key");
            let close = closes[0];
            assert_eq!(close.label, "×", "{kind:?}/{size:?} close label");
            assert!(
                close.v_max <= header_limit + 1e-6,
                "{kind:?}/{size:?} close v_max={} > {header_limit}",
                close.v_max
            );
            assert!(
                close.u_min > 0.8,
                "{kind:?}/{size:?} close must be at right side, u_min={}",
                close.u_min
            );
            let max_u = layout
                .keys()
                .iter()
                .map(|k| k.u_max)
                .fold(0.0_f32, f32::max);
            assert!(
                close.u_max >= max_u - 1e-4,
                "{kind:?}/{size:?} close must be rightmost: {} vs {max_u}",
                close.u_max
            );
        }
    }
}

#[test]
fn lock_keys_follow_size_presets_and_us_layouts_include_menu() {
    for kind in KINDS {
        for size in SIZES {
            let layout = KeyboardLayout::for_preset(kind, size);
            let caps = key_with_kind(&layout, KeyKind::Lock(LockKey::CapsLock))
                .unwrap_or_else(|| panic!("{kind:?}/{size:?} missing CapsLock"));
            assert_eq!(caps.scancode, 0x3A);

            let scroll = key_with_kind(&layout, KeyKind::Lock(LockKey::ScrollLock));
            match size {
                KeyboardSize::Minimum => assert!(scroll.is_none()),
                KeyboardSize::Compact | KeyboardSize::FullSize => {
                    let key = scroll.expect("Compact/FullSize need ScrollLock");
                    assert_eq!(key.scancode, 0x46);
                }
            }

            let num = key_with_kind(&layout, KeyKind::Lock(LockKey::NumLock));
            match size {
                KeyboardSize::FullSize => {
                    let key = num.expect("FullSize needs NumLock");
                    assert_eq!(key.scancode, 0x45);
                    assert!(key.extended, "NumLock must be extended");
                }
                KeyboardSize::Minimum | KeyboardSize::Compact => assert!(num.is_none()),
            }

            if kind == KeyboardLayoutKind::Us {
                let menu = key_copy(&layout, "Menu");
                assert_eq!(menu.scancode, 0x5D);
                assert!(menu.extended, "US Menu must be extended");
                assert_eq!(menu.kind, KeyKind::Normal);
            }
        }
    }
}
