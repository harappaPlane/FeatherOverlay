use domain::{KeyDef, KeyKind, KeyboardLayout, KeyboardLayoutKind, KeyboardSize, LockKey};

const KINDS: [KeyboardLayoutKind; 2] = [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us];

fn key_copy(layout: &KeyboardLayout, label: &str) -> KeyDef {
    *layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key {label:?}"))
}

fn cx(key: KeyDef) -> f32 {
    (key.u_min + key.u_max) * 0.5
}

fn cy(key: KeyDef) -> f32 {
    (key.v_min + key.v_max) * 0.5
}

fn assert_row_left_to_right(layout: &KeyboardLayout, labels: &[&str]) {
    let keys: Vec<KeyDef> = labels.iter().map(|l| key_copy(layout, l)).collect();
    for pair in keys.windows(2) {
        assert!(
            (cy(pair[0]) - cy(pair[1])).abs() < 1e-3,
            "{:?} and {:?} must share a row",
            pair[0].label,
            pair[1].label
        );
        assert!(
            pair[0].u_max <= pair[1].u_min + 1e-4,
            "{:?} must be left of {:?}",
            pair[0].label,
            pair[1].label
        );
    }
}

#[test]
fn minimum_preset_has_right_two_column_nav_and_copy_paste() {
    for kind in KINDS {
        let layout = KeyboardLayout::for_preset(kind, KeyboardSize::Minimum);
        for label in [
            "PRNT", "INS", "←", "DEL", "→", "HOME", "↑", "PGUP", "↓", "PGDN", "Copy", "Paste",
        ] {
            let _ = key_copy(&layout, label);
        }
        assert_eq!(key_copy(&layout, "Copy").kind, KeyKind::ShortcutCopy);
        assert_eq!(key_copy(&layout, "Paste").kind, KeyKind::ShortcutPaste);

        for (left, right) in [
            ("PRNT", "INS"),
            ("←", "DEL"),
            ("→", "HOME"),
            ("↑", "PGUP"),
            ("↓", "PGDN"),
            ("Copy", "Paste"),
        ] {
            let l = key_copy(&layout, left);
            let r = key_copy(&layout, right);
            assert!(
                (cy(l) - cy(r)).abs() < 1e-3,
                "{kind:?} Minimum {left}/{right} must share a row"
            );
            assert!(
                l.u_max <= r.u_min + 1e-4,
                "{kind:?} Minimum {left} must be left of {right}"
            );
        }
    }
}

#[test]
fn compact_preset_has_three_column_tkl_nav_and_inverted_t_arrows() {
    for kind in KINDS {
        let layout = KeyboardLayout::for_preset(kind, KeyboardSize::Compact);
        assert_row_left_to_right(&layout, &["PRNT", "SCRLK", "PAUSE"]);
        assert_row_left_to_right(&layout, &["INS", "HOME", "PGUP"]);
        assert_row_left_to_right(&layout, &["DEL", "END", "PGDN"]);
        assert_eq!(
            key_copy(&layout, "SCRLK").kind,
            KeyKind::Lock(LockKey::ScrollLock)
        );
        assert_eq!(key_copy(&layout, "Copy").kind, KeyKind::ShortcutCopy);
        assert_eq!(key_copy(&layout, "Paste").kind, KeyKind::ShortcutPaste);

        let up = key_copy(&layout, "↑");
        let down = key_copy(&layout, "↓");
        let left = key_copy(&layout, "←");
        let right = key_copy(&layout, "→");
        assert!((cx(up) - cx(down)).abs() < 1e-3, "{kind:?} arrow column");
        assert!(up.v_max < down.v_min, "{kind:?} up must be above down");
        assert!(
            left.u_max < down.u_min && down.u_max < right.u_min,
            "{kind:?} left/down/right arrow row"
        );
    }
}

#[test]
fn full_size_adds_four_column_numpad_with_tall_plus_and_enter() {
    for kind in KINDS {
        let compact = KeyboardLayout::for_preset(kind, KeyboardSize::Compact);
        let full = KeyboardLayout::for_preset(kind, KeyboardSize::FullSize);
        for ck in compact.keys() {
            assert!(
                full.keys()
                    .iter()
                    .any(|fk| fk.label == ck.label && fk.kind == ck.kind),
                "{kind:?} FullSize missing Compact key {:?}",
                ck.label
            );
        }

        let num_lock = full
            .keys()
            .iter()
            .find(|k| k.kind == KeyKind::Lock(LockKey::NumLock))
            .expect("FullSize NUM LK");
        assert_eq!(num_lock.label, "NUM LK");
        assert_eq!(num_lock.scancode, 0x45);
        assert!(num_lock.extended);
        let num_left = num_lock.u_min - 1e-3;

        let numpad: Vec<KeyDef> = full
            .keys()
            .iter()
            .copied()
            .filter(|k| k.kind != KeyKind::CloseKeyboard && k.u_min >= num_left)
            .collect();
        for label in [
            "NUM LK", "/", "*", "-", "+", "7", "8", "9", "4", "5", "6", "1", "2", "3", "0", ".",
            "Enter",
        ] {
            assert!(
                numpad.iter().any(|k| k.label == label),
                "{kind:?} FullSize numpad missing {label:?}"
            );
        }

        let top_row = ["NUM LK", "/", "*", "-"];
        let top_keys: Vec<KeyDef> = top_row
            .iter()
            .map(|label| {
                *numpad
                    .iter()
                    .find(|k| k.label == *label)
                    .unwrap_or_else(|| panic!("missing numpad key {label}"))
            })
            .collect();
        for pair in top_keys.windows(2) {
            assert!((cy(pair[0]) - cy(pair[1])).abs() < 1e-3);
            assert!(pair[0].u_max <= pair[1].u_min + 1e-4);
        }
        let mut cols: Vec<f32> = top_keys.iter().map(|k| cx(*k)).collect();
        cols.sort_by(f32::total_cmp);
        for pair in cols.windows(2) {
            assert!(pair[1] - pair[0] > 1e-3, "{kind:?} numpad needs 4 columns");
        }

        let num7 = *numpad.iter().find(|k| k.label == "7").expect("numpad 7");
        let base_h = num7.v_max - num7.v_min;
        let plus = *numpad.iter().find(|k| k.label == "+").expect("numpad +");
        let enter = *numpad
            .iter()
            .find(|k| k.label == "Enter")
            .expect("numpad Enter");
        assert!(
            plus.v_max - plus.v_min > base_h * 1.5,
            "{kind:?} numpad + must be tall"
        );
        assert!(
            enter.v_max - enter.v_min > base_h * 1.5,
            "{kind:?} numpad Enter must be tall"
        );
    }
}
