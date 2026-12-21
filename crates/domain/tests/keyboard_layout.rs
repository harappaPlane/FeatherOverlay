use domain::{
    KeyDef, KeyKind, KeyboardLayout, KeyboardLayoutKind, KeyboardSize, LayoutSpec, ModKey,
};
use glam::Vec2;

const KINDS: [KeyboardLayoutKind; 2] = [KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us];
const SIZES: [KeyboardSize; 3] = [
    KeyboardSize::Minimum,
    KeyboardSize::Compact,
    KeyboardSize::FullSize,
];

fn find_key<'a>(layout: &'a KeyboardLayout, label: &str) -> &'a KeyDef {
    layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key {label:?}"))
}

#[test]
fn all_six_presets_match_dimensions_width_scale_and_aspect_ratio() {
    let expected = [
        (KeyboardSize::Minimum, (960_u32, 320_u32), 0.85_f32),
        (KeyboardSize::Compact, (1152_u32, 360_u32), 1.0_f32),
        (KeyboardSize::FullSize, (1280_u32, 432_u32), 1.12_f32),
    ];

    for kind in KINDS {
        assert_eq!(
            KeyboardLayout::for_kind(kind).spec(),
            LayoutSpec::for_preset(kind, KeyboardSize::Compact),
            "{kind:?} default for_kind must match Compact"
        );
        for (size, (w, h), scale) in expected {
            let spec = LayoutSpec::for_preset(kind, size);
            let layout = KeyboardLayout::for_preset(kind, size);
            assert_eq!(layout.spec(), spec);
            assert_eq!(spec.kind, kind);
            assert_eq!(spec.size, size);
            assert_eq!(spec.dimensions(), (w, h));
            assert_eq!((spec.width_px, spec.height_px), (w, h));
            assert!((spec.width_scale - scale).abs() < 1e-6);
            let expected_ar = w as f32 / h as f32;
            assert!((spec.aspect_ratio() - expected_ar).abs() < 1e-6);
            assert!((layout.aspect_ratio() - expected_ar).abs() < 1e-6);
            assert!((spec.effective_width_meters(0.8) - 0.8 * scale).abs() < 1e-6);
        }
    }
}

#[test]
fn all_six_presets_have_valid_non_overlapping_uvs_and_sequential_ids() {
    let eps = 1e-6_f32;
    for kind in KINDS {
        for size in SIZES {
            let layout = KeyboardLayout::for_preset(kind, size);
            let keys = layout.keys();
            assert!(!keys.is_empty(), "{kind:?}/{size:?} must have keys");
            assert!(keys.len() < 128, "{kind:?}/{size:?} must fit < 128 keys");

            for (idx, a) in keys.iter().enumerate() {
                assert_eq!(a.id as usize, idx, "{kind:?}/{size:?} non-sequential id");
                assert_eq!(layout.key_by_id(a.id), Some(a));
                assert!(
                    a.u_min >= 0.0 && a.u_max <= 1.0 && a.u_min < a.u_max,
                    "{kind:?}/{size:?} key {:?} bad u=[{}, {}]",
                    a.label,
                    a.u_min,
                    a.u_max
                );
                assert!(
                    a.v_min >= 0.0 && a.v_max <= 1.0 && a.v_min < a.v_max,
                    "{kind:?}/{size:?} key {:?} bad v=[{}, {}]",
                    a.label,
                    a.v_min,
                    a.v_max
                );

                let center = Vec2::new((a.u_min + a.u_max) * 0.5, (a.v_min + a.v_max) * 0.5);
                assert_eq!(
                    layout.hit_test(center).map(|(id, k)| (id, k.id)),
                    Some((a.id, a.id)),
                    "{kind:?}/{size:?} hit_test center mismatch for {:?}",
                    a.label
                );

                for b in keys.iter().skip(idx + 1) {
                    let overlap_u = a.u_min < b.u_max - eps && a.u_max > b.u_min + eps;
                    let overlap_v = a.v_min < b.v_max - eps && a.v_max > b.v_min + eps;
                    assert!(
                        !(overlap_u && overlap_v),
                        "{kind:?}/{size:?} UV overlap between {:?} and {:?}",
                        a.label,
                        b.label
                    );
                }
            }

            assert!(layout.key_by_id(keys.len() as u8).is_none());
            for bad in [Vec2::NAN, Vec2::INFINITY, Vec2::new(-0.05, 0.5)] {
                assert!(layout.hit_test(bad).is_none());
            }
        }
    }
}

#[test]
fn win_key_label_and_extended_scancode_flags_hold_across_all_presets() {
    let extended_labels = [
        "↑", "↓", "←", "→", "Home", "End", "PgUp", "PgDn", "Ins", "Del", "Win", "RCtrl", "RAlt",
        "R-Ctrl", "R-Alt",
    ];

    for kind in KINDS {
        for size in SIZES {
            let layout = KeyboardLayout::for_preset(kind, size);
            let win = find_key(&layout, "Win");
            assert_eq!(win.scancode, 0x5B, "{kind:?}/{size:?} Win scancode");
            assert!(win.extended, "{kind:?}/{size:?} Win must be extended");
            assert_eq!(win.kind, KeyKind::Modifier(ModKey::Win));

            for key in layout.keys() {
                if extended_labels.contains(&key.label) {
                    assert!(
                        key.extended,
                        "{kind:?}/{size:?} key {:?} must have extended=true",
                        key.label
                    );
                }
            }
        }
    }
}

#[test]
fn size_presets_include_expected_navigation_function_and_arrow_blocks() {
    for kind in KINDS {
        let min = KeyboardLayout::for_preset(kind, KeyboardSize::Minimum);
        let cmp = KeyboardLayout::for_preset(kind, KeyboardSize::Compact);
        let full = KeyboardLayout::for_preset(kind, KeyboardSize::FullSize);

        assert!(min.keys().len() < cmp.keys().len());
        assert!(cmp.keys().len() < full.keys().len());
        assert!(!min.keys().iter().any(|k| k.label == "F1"));
        assert!(!cmp.keys().iter().any(|k| k.label == "F1"));

        for lbl in ["Del", "Home", "End", "↑", "↓", "←", "→"] {
            let _ = find_key(&cmp, lbl);
        }
        for lbl in [
            "Esc", "F1", "F12", "Ins", "Home", "PgUp", "Del", "End", "PgDn", "↑", "↓", "←", "→",
        ] {
            let _ = find_key(&full, lbl);
        }

        for layout in [&cmp, &full] {
            let up = find_key(layout, "↑");
            let down = find_key(layout, "↓");
            let left = find_key(layout, "←");
            let right = find_key(layout, "→");
            let up_cx = (up.u_min + up.u_max) * 0.5;
            let down_cx = (down.u_min + down.u_max) * 0.5;
            assert!((up_cx - down_cx).abs() < 1e-3);
            assert!(up.v_max < down.v_min);
            assert!(left.u_max < down.u_min && down.u_max < right.u_min);
        }
    }

    for size in SIZES {
        let jis = KeyboardLayout::for_preset(KeyboardLayoutKind::Jis, size);
        let enters: Vec<_> = jis.keys().iter().filter(|k| k.label == "Enter").collect();
        assert_eq!(enters.len(), 1, "JIS {size:?} must have single Enter");
        assert_eq!(enters[0].scancode, 0x1C);
        assert!(!enters[0].extended);
    }
}
