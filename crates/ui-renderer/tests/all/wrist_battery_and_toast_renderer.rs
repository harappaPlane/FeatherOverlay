use crate::common;
use common::frame_support::{
    changed_in, frame_is_clear, pixel, rect_has_visible, rect_is_transparent,
};
use common::palette_with;
use common::premul_ok;
use domain::{
    DeviceBattery, DeviceRole, Language, MAX_TRACKED_DEVICES, WRIST_BATTERY_TEX_HEIGHT,
    WRIST_BATTERY_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
    WRIST_TOAST_VISIBLE_SLOTS, WristToast, WristToastEntry,
};
use ui_renderer::{
    DirtyRect, FontCache, WristBatteryRenderSnapshot, WristBatteryRenderer,
    WristToastRenderSnapshot, WristToastRenderer,
};
const SAT_W: u32 = 424;
const CARD_RECT: (u32, u32, u32, u32) = (0, 56, 408, 128);
fn batteries_all_present() -> [DeviceBattery; MAX_TRACKED_DEVICES] {
    let mut out = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = DeviceBattery {
            present: true,
            level: (0.05 + i as f32 * 0.06).min(0.99),
            is_charging: i % 3 == 0,
        };
    }
    out
}
fn toast_entries(count: usize) -> [Option<WristToastEntry>; WRIST_TOAST_VISIBLE_SLOTS] {
    let mut entries = [None; WRIST_TOAST_VISIBLE_SLOTS];
    for (i, slot) in entries.iter_mut().take(count).enumerate() {
        let toast = if i % 2 == 0 {
            WristToast::low_battery(DeviceRole::Hmd, 15 - i as u8)
        } else {
            WristToast::notice("notice text")
        };
        *slot = Some(WristToastEntry {
            id: i as u32 + 1,
            toast,
            received_at_ms: 0,
        });
    }
    entries
}
fn toast_snapshot(
    entries: [Option<WristToastEntry>; WRIST_TOAST_VISIBLE_SLOTS],
    total_count: usize,
    language: Language,
) -> WristToastRenderSnapshot<'static> {
    WristToastRenderSnapshot {
        entries,
        windows_cards: [None; WRIST_TOAST_VISIBLE_SLOTS],
        now_ms: 0,
        total_count,
        scroll_row: 0,
        hovered: None,
        pressed: None,
        language,
    }
}
#[test]
fn battery_satellite_dimensions_renders_sixteen_devices_and_scrolls_rows() {
    let mut renderer = WristBatteryRenderer::new();
    assert_eq!(renderer.dimensions(), (424, 424));
    let mut fonts = FontCache::new();
    let batteries = batteries_all_present();
    for theme in ["charcoal", "paper"] {
        for lang in [Language::Ja, Language::En] {
            let palette = palette_with(theme, false, 1.0);
            let mut frames = Vec::new();
            for scroll_row in 0..=5 {
                let snap = WristBatteryRenderSnapshot {
                    batteries,
                    scroll_row,
                    language: lang,
                };
                let out = renderer.render(&snap, &palette, &mut fonts);
                assert_eq!(
                    (out.width, out.height),
                    (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT)
                );
                assert_eq!(out.dirty, DirtyRect::full(424, 424));
                let frame = out.pixels_rgba_pm.to_vec();
                assert!(premul_ok(&frame), "{theme}/{lang:?} row {scroll_row}");
                assert!(frame.as_chunks::<4>().0.iter().any(|c| c[3] > 0));
                assert!(
                    pixel(&frame, SAT_W, 212, 8)[3] > 0,
                    "{theme}/{lang:?} row {scroll_row}: glass frame missing"
                );
                assert!(rect_has_visible(&frame, SAT_W, (406, 18, 6, 388)));
                frames.push(frame);
            }
            assert_ne!(frames[0], frames[5], "{theme}/{lang:?}: scroll rows");
        }
    }
}
#[test]
fn battery_satellite_handles_nan_and_non_finite_levels() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut renderer = WristBatteryRenderer::new();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        for (i, slot) in batteries.iter_mut().enumerate() {
            *slot = DeviceBattery {
                present: i < 4,
                level: if i == 0 { bad } else { 0.5 },
                is_charging: i % 2 == 0,
            };
        }
        let snap = WristBatteryRenderSnapshot {
            batteries,
            scroll_row: 0,
            language: Language::En,
        };
        let out = renderer.render(&snap, &palette, &mut fonts);
        assert_eq!((out.width, out.height), (424, 424));
        assert!(premul_ok(out.pixels_rgba_pm), "{bad}");
        assert!(rect_has_visible(
            out.pixels_rgba_pm,
            SAT_W,
            (20, 18, 176, 120)
        ));
    }
}
#[test]
fn toast_satellite_dimensions_and_zero_count_stay_fully_transparent() {
    let mut renderer = WristToastRenderer::new();
    assert_eq!(renderer.dimensions(), (424, 468));
    let mut fonts = FontCache::new();
    for theme in ["charcoal", "paper"] {
        for lang in [Language::Ja, Language::En] {
            let palette = palette_with(theme, false, 1.0);
            let snap = toast_snapshot([None; WRIST_TOAST_VISIBLE_SLOTS], 0, lang);
            let out = renderer.render(&snap, &palette, &mut fonts);
            assert_eq!(
                (out.width, out.height),
                (WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT)
            );
            assert_eq!(out.dirty, DirtyRect::full(424, 468));
            assert!(
                frame_is_clear(out.pixels_rgba_pm),
                "{theme}/{lang:?}: zero-count toast must be transparent"
            );
        }
    }
}
#[test]
fn toast_satellite_stack_corners_gaps_clear_pill_and_scrollbar() {
    let mut renderer = WristToastRenderer::new();
    let mut fonts = FontCache::new();
    let corners = [(0, 0), (423, 0), (0, 467), (423, 467)];
    for theme in ["charcoal", "paper"] {
        for lang in [Language::Ja, Language::En] {
            let palette = palette_with(theme, false, 1.0);
            let two = toast_snapshot(toast_entries(2), 2, lang);
            let out = renderer.render(&two, &palette, &mut fonts);
            assert_eq!((out.width, out.height), (424, 468));
            assert!(premul_ok(out.pixels_rgba_pm));
            let two = out.pixels_rgba_pm.to_vec();
            for (x, y) in corners {
                assert_eq!(
                    pixel(&two, SAT_W, x, y)[3],
                    0,
                    "{theme}/{lang:?} corner ({x},{y})"
                );
            }
            assert!(rect_is_transparent(&two, SAT_W, (0, 184, 408, 14)));
            assert!(rect_is_transparent(&two, SAT_W, (0, 326, 408, 14)));
            assert!(rect_has_visible(&two, SAT_W, (274, 0, 144, 44)));
            assert!(rect_is_transparent(&two, SAT_W, (0, 0, 200, 44)));
            assert!(rect_has_visible(&two, SAT_W, (20, 70, 360, 100)));
            assert!(rect_has_visible(&two, SAT_W, (20, 212, 360, 100)));
            assert!(rect_is_transparent(&two, SAT_W, (0, 340, 408, 128)));
            assert!(rect_is_transparent(&two, SAT_W, (416, 56, 6, 412)));
            let four = toast_snapshot(toast_entries(3), 4, lang);
            let out = renderer.render(&four, &palette, &mut fonts);
            assert!(premul_ok(out.pixels_rgba_pm));
            let four = out.pixels_rgba_pm.to_vec();
            assert!(rect_has_visible(&four, SAT_W, (416, 56, 6, 412)));
            assert!(rect_has_visible(&four, SAT_W, (20, 354, 360, 100)));
            assert!(rect_has_visible(&four, SAT_W, (274, 0, 144, 44)));
            assert!(rect_is_transparent(&four, SAT_W, (0, 184, 408, 14)));
            assert!(rect_is_transparent(&four, SAT_W, (0, 326, 408, 14)));
            for (x, y) in corners {
                assert_eq!(pixel(&four, SAT_W, x, y)[3], 0);
            }
            let other = if lang == Language::Ja {
                Language::En
            } else {
                Language::Ja
            };
            let other_snap = toast_snapshot(toast_entries(3), 4, other);
            let out = renderer.render(&other_snap, &palette, &mut fonts);
            assert!(changed_in(&four, out.pixels_rgba_pm, SAT_W, (274, 0, 144, 44)) > 0);
            assert!(changed_in(&four, out.pixels_rgba_pm, SAT_W, CARD_RECT) > 0);
        }
    }
}
