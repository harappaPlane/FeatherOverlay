use std::cell::RefCell;
use std::ffi::c_void;

use domain::{MAX_DESKTOP_WINDOWS, OverlayId, ThemePalette, UiConfig};
use vr_openvr::openvr_capi::{VR_IVROverlay_FnTable, VR_OVERLAY_ERROR_NONE, VROverlayHandle_t};
use vr_openvr::overlay::laser::{
    LASER_DOT_TEX_SIZE, generate_laser_beam_rgba_colored, generate_laser_dot_rgba_colored,
    set_laser_color_textures,
};
use vr_openvr::overlay::{OVERLAY_SLOT_COUNT, is_premultiplied_overlay, overlay_slot_index};

type RawCall = (VROverlayHandle_t, u32, u32, u32, Vec<u8>);

thread_local! {
    static RAW_CALLS: RefCell<Vec<RawCall>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn mock_set_raw(
    handle: VROverlayHandle_t,
    buf: *mut c_void,
    w: u32,
    h: u32,
    depth: u32,
) -> i32 {
    let len = (w as usize) * (h as usize) * (depth as usize);
    let bytes = unsafe { std::slice::from_raw_parts(buf.cast::<u8>(), len) }.to_vec();
    RAW_CALLS.with(|c| c.borrow_mut().push((handle, w, h, depth, bytes)));
    VR_OVERLAY_ERROR_NONE
}

#[test]
fn overlay_slot_mapping_covers_26_slots_and_rejects_out_of_range_window_ids() {
    assert_eq!((OVERLAY_SLOT_COUNT, MAX_DESKTOP_WINDOWS), (26, 8));
    let mut seen = [false; OVERLAY_SLOT_COUNT];
    for wid in 0..MAX_DESKTOP_WINDOWS as u8 {
        let dt_idx = overlay_slot_index(OverlayId::Desktop(wid)).expect("Desktop slot");
        let bar_idx = overlay_slot_index(OverlayId::DesktopBar(wid)).expect("DesktopBar slot");
        assert!(dt_idx < 8 && (8..16).contains(&bar_idx));
        assert!(!seen[dt_idx] && !seen[bar_idx]);
        seen[dt_idx] = true;
        seen[bar_idx] = true;
    }
    assert_eq!(overlay_slot_index(OverlayId::Keyboard), Some(16));
    assert_eq!(overlay_slot_index(OverlayId::Wrist), Some(17));
    assert_eq!(overlay_slot_index(OverlayId::WristMedia), Some(18));
    assert_eq!(overlay_slot_index(OverlayId::WristBattery), Some(19));
    assert_eq!(overlay_slot_index(OverlayId::WristToast), Some(20));
    assert_eq!(overlay_slot_index(OverlayId::Settings), Some(21));
    for bad in [8_u8, 9, 16, 127, u8::MAX] {
        assert_eq!(overlay_slot_index(OverlayId::Desktop(bad)), None);
        assert_eq!(overlay_slot_index(OverlayId::DesktopBar(bad)), None);
    }
}

#[test]
fn premultiplied_overlay_flags_apply_to_all_desktop_bars_keyboard_wrist_and_settings_only() {
    for wid in 0..MAX_DESKTOP_WINDOWS as u8 {
        assert!(!is_premultiplied_overlay(OverlayId::Desktop(wid)));
        assert!(is_premultiplied_overlay(OverlayId::DesktopBar(wid)));
    }
    assert!(is_premultiplied_overlay(OverlayId::Keyboard));
    assert!(is_premultiplied_overlay(OverlayId::Wrist));
    assert!(is_premultiplied_overlay(OverlayId::WristMedia));
    assert!(is_premultiplied_overlay(OverlayId::WristBattery));
    assert!(is_premultiplied_overlay(OverlayId::WristToast));
    assert!(is_premultiplied_overlay(OverlayId::Settings));
    for bad in [8_u8, 15, u8::MAX] {
        assert!(!is_premultiplied_overlay(OverlayId::Desktop(bad)));
        assert!(!is_premultiplied_overlay(OverlayId::DesktopBar(bad)));
    }
}

#[test]
fn colored_laser_beam_and_dot_preserve_non_premultiplied_halo_free_rgb_for_all_themes() {
    let ui = UiConfig::default();
    let (bw, bh, ds) = (4_u32, 16_u32, LASER_DOT_TEX_SIZE);
    for theme in ["charcoal", "paper", "stone", "midnight"] {
        let color = ThemePalette::builtin(theme, &ui).unwrap().laser;
        let [r, g, b, _] = color.0;
        let beam = generate_laser_beam_rgba_colored(bw, bh, color);
        assert_eq!(beam.len(), (bw * bh * 4) as usize);
        for y in 0..bh {
            for x in 0..bw {
                let i = ((y * bw + x) as usize) * 4;
                let expected = if y < bh / 2 {
                    [r, g, b, 255]
                } else {
                    [r, g, b, 0]
                };
                assert_eq!(&beam[i..i + 4], &expected, "{theme} beam ({x},{y})");
            }
        }
        let dot = generate_laser_dot_rgba_colored(ds, color);
        assert_eq!(dot.len(), (ds * ds * 4) as usize);
        let px_at = |x: u32, y: u32| {
            let i = ((y * ds + x) as usize) * 4;
            [dot[i], dot[i + 1], dot[i + 2], dot[i + 3]]
        };
        assert_eq!(px_at(ds / 2, ds / 2)[3], 255);
        for (cx, cy) in [(0, 0), (ds - 1, 0), (0, ds - 1), (ds - 1, ds - 1)] {
            assert_eq!(px_at(cx, cy), [r, g, b, 0], "{theme} corner");
        }
        let (mut saw_fade, mut saw_ring) = (false, false);
        for y in 0..ds {
            for x in 0..ds {
                let px = px_at(x, y);
                if px[3] == 0 {
                    assert_eq!(px, [r, g, b, 0], "{theme} halo check");
                } else if px[3] < 255 {
                    saw_fade = true;
                    assert_eq!(&px[0..3], &[r, g, b], "{theme} non-premul fade");
                } else if px == [r, g, b, 255] {
                    saw_ring = true;
                }
            }
        }
        assert!(saw_fade && saw_ring, "{theme} fade/ring missing");
    }
    let color = ThemePalette::builtin("charcoal", &ui).unwrap().laser;
    assert_eq!(generate_laser_beam_rgba_colored(0, 0, color).len(), 4);
    assert_eq!(generate_laser_dot_rgba_colored(0, color).len(), 4);
}

#[test]
fn set_laser_color_textures_submits_raw_rgba8_for_beam_and_dot() {
    let color = ThemePalette::builtin("midnight", &UiConfig::default())
        .unwrap()
        .laser;
    let mut tbl: VR_IVROverlay_FnTable = unsafe { std::mem::zeroed() };
    tbl.SetOverlayRaw = Some(mock_set_raw);
    RAW_CALLS.with(|c| c.borrow_mut().clear());
    unsafe { set_laser_color_textures(&tbl, 1001, 2002, color) }.expect("set laser color");
    RAW_CALLS.with(|c| {
        let calls = c.borrow();
        assert_eq!(calls.len(), 2);
        assert_eq!((calls[0].0, calls[0].3), (1001, 4));
        assert_eq!(
            calls[0].4,
            generate_laser_beam_rgba_colored(calls[0].1, calls[0].2, color)
        );
        assert_eq!(
            (calls[1].0, calls[1].1, calls[1].2, calls[1].3),
            (2002, LASER_DOT_TEX_SIZE, LASER_DOT_TEX_SIZE, 4)
        );
        assert_eq!(
            calls[1].4,
            generate_laser_dot_rgba_colored(LASER_DOT_TEX_SIZE, color)
        );
    });
}
