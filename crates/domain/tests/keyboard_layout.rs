use domain::{KeyKind, KeyboardLayout, KeyboardLayoutKind, ModKey};

const KINDS: [KeyboardLayoutKind; 2] = [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us];

fn find_key(layout: KeyboardLayout, label: &str) -> domain::KeyDef {
    *layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key {label}"))
}

#[test]
fn jis_has_single_enter_spanning_rows_two_and_three() {
    let layout = KeyboardLayout::for_kind(KeyboardLayoutKind::Jis);
    let enters: Vec<_> = layout
        .keys()
        .iter()
        .filter(|k| k.label == "Enter")
        .collect();
    assert_eq!(enters.len(), 1, "JIS must have exactly one Enter key");
    let enter = enters[0];
    assert_eq!(enter.scancode, 0x1C);
    assert!(!enter.extended);
    assert!(
        enter.v_max - enter.v_min > 0.30,
        "JIS Enter must span rows 2..=3, got v=[{}, {}]",
        enter.v_min,
        enter.v_max
    );
    assert!(
        enter.v_min < 0.5 && enter.v_max > 0.5,
        "Enter must cross row 2/3 boundary"
    );
}

#[test]
fn both_layouts_have_extended_win_key_and_inverted_t_arrows() {
    let mut checked_win = 0_u32;
    let mut checked_arrows = 0_u32;
    for kind in KINDS {
        let layout = KeyboardLayout::for_kind(kind);
        let win = find_key(layout, "Win");
        assert_eq!(win.scancode, 0x5B, "{kind:?} Win scancode");
        assert!(win.extended, "{kind:?} Win must be extended");
        assert_eq!(
            win.kind,
            KeyKind::Modifier(ModKey::Win),
            "{kind:?} Win kind"
        );
        checked_win += 1;

        let up = find_key(layout, "↑");
        let down = find_key(layout, "↓");
        let up_cx = (up.u_min + up.u_max) * 0.5;
        let down_cx = (down.u_min + down.u_max) * 0.5;
        assert!(
            (up_cx - down_cx).abs() < 1e-4,
            "{kind:?} up center {up_cx} must align with down center {down_cx}"
        );
        assert!(
            up.v_max < down.v_min,
            "{kind:?} up arrow must sit directly above down arrow"
        );
        checked_arrows += 1;
    }
    assert_eq!(checked_win, 2, "both layouts must be checked for Win key");
    assert_eq!(checked_arrows, 2, "both layouts must be checked for arrows");
}
