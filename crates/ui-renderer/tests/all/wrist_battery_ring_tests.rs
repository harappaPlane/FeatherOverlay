use crate::common;
use common::frame_support::{changed_in, pixel, rect_has_visible};
use common::{charcoal, check_cmd, drawn, palette_with, premul_ok};
use domain::{
    DeviceBattery, Language, MAX_TRACKED_DEVICES, Rgba8, ThemePalette,
    WRIST_BATTERY_TEX_WIDTH as SAT_W,
};
use ui_renderer::{
    ALL_ICONS, DirtyRect, FontCache, FontRole, GlassSurface, IconId, WristBatteryRenderSnapshot,
    WristBatteryRenderer, icon_commands, strings,
};

const RING_TOP: (u32, u32) = (70, 45);
const RING_BOX: (u32, u32, u32, u32) = (30, 38, 80, 80);
const BOLT_RECT: (u32, u32, u32, u32) = (62, 102, 16, 16);
const SCROLLBAR_RECT: (u32, u32, u32, u32) = (406, 18, 6, 388);

fn bat(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

fn snap(batteries: [DeviceBattery; MAX_TRACKED_DEVICES]) -> WristBatteryRenderSnapshot {
    WristBatteryRenderSnapshot {
        batteries,
        scroll_row: 0,
        language: Language::En,
    }
}

fn snap_single(slot: usize, battery: DeviceBattery) -> WristBatteryRenderSnapshot {
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    batteries[slot] = battery;
    snap(batteries)
}

fn snap_present(count: usize) -> WristBatteryRenderSnapshot {
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for battery in batteries.iter_mut().take(count) {
        *battery = bat(0.60, false);
    }
    snap(batteries)
}

fn render(snap: &WristBatteryRenderSnapshot, palette: &ThemePalette) -> Vec<u8> {
    let (mut r, mut f) = (WristBatteryRenderer::new(), FontCache::new());
    r.render(snap, palette, &mut f).pixels_rgba_pm.to_vec()
}

fn render_single(slot: usize, level: f32, charging: bool, palette: &ThemePalette) -> Vec<u8> {
    render(&snap_single(slot, bat(level, charging)), palette)
}

fn center_icon(frame: &[u8], tx: u32, ty: u32) -> Vec<[u8; 4]> {
    let (x0, y0) = (tx + 31, ty + 41);
    let row = |y: u32| (x0..x0 + 38).map(move |x| pixel(frame, SAT_W, x, y));
    (y0..y0 + 38).flat_map(row).collect()
}

#[test]
fn device_icons_are_registered_bounded_and_render_premultiplied() {
    let palette = charcoal();
    for icon in [
        IconId::Hmd,
        IconId::ControllerLeft,
        IconId::ControllerRight,
        IconId::Tracker,
    ] {
        assert!(ALL_ICONS.contains(&icon), "{icon:?} not in ALL_ICONS");
        let cmds = icon_commands(icon);
        assert!(!cmds.is_empty(), "{icon:?} has no path commands");
        for cmd in cmds.iter().copied() {
            check_cmd(cmd, icon);
        }
        let mut surface = GlassSurface::new(64, 64).expect("surface");
        surface.clear_base();
        surface.draw_icon(icon, 8.0, 8.0, 24.0, 2.0, palette.text_primary);
        let out = surface.output(DirtyRect::full(64, 64));
        let visible = drawn(out.pixels_rgba_pm) && premul_ok(out.pixels_rgba_pm);
        assert!(visible, "{icon:?}");
    }
}

#[test]
fn battery_tile_icons_match_slot_roles() {
    let palette = palette_with("charcoal", false, 1.0);
    let frames: Vec<_> = (0..=4)
        .map(|slot| render_single(slot, 0.60, false, &palette))
        .collect();
    let icon = |slot: usize| center_icon(&frames[slot], 20, 18);
    for (slot, frame) in frames.iter().enumerate().take(4) {
        assert!(premul_ok(frame), "slot {slot}");
        for other in 0..slot {
            assert_ne!(icon(slot), icon(other), "slots {slot}/{other} icons");
        }
    }
    assert_eq!(icon(3), icon(4), "slots 3 and 4 must share Tracker");
}

#[test]
fn battery_ring_thresholds_zero_track_and_charging_bolt() {
    for theme in ["charcoal", "paper"] {
        let palette = palette_with(theme, false, 1.0);
        let zero = render_single(0, 0.0, false, &palette);
        let pct19 = render_single(0, 0.19, false, &palette);
        let pct20 = render_single(0, 0.20, false, &palette);
        let pct49 = render_single(0, 0.49, false, &palette);
        let pct50 = render_single(0, 0.50, false, &palette);
        let full = render_single(0, 1.0, false, &palette);
        for frame in [&zero, &pct19, &pct20, &pct49, &pct50, &full] {
            assert!(premul_ok(frame), "{theme}: premultiplied pixels");
        }
        let top = |frame: &[u8]| pixel(frame, SAT_W, RING_TOP.0, RING_TOP.1);
        assert_ne!(top(&zero), top(&full), "{theme}: 0% vs 100% ring top");
        let mut alt = palette;
        alt.accent = Rgba8::new(255, 0, 255, 255);
        let zero_alt = render_single(0, 0.0, false, &alt);
        assert_eq!(top(&zero), top(&zero_alt), "{theme}: 0% paints track only");
        let full_alt = render_single(0, 1.0, false, &alt);
        assert_ne!(top(&full), top(&full_alt), "{theme}: 100% uses accent");
        let t19 = changed_in(&pct19, &pct20, SAT_W, RING_BOX);
        assert!(t19 > 0, "{theme}: 19/20");
        let t49 = changed_in(&pct49, &pct50, SAT_W, RING_BOX);
        assert!(t49 > 0, "{theme}: 49/50");
        let full_charging = render_single(0, 1.0, true, &palette);
        let bolt_full = changed_in(&full, &full_charging, SAT_W, BOLT_RECT);
        assert!(bolt_full > 0, "{theme}: bolt at 100%");
        let zero_charging = render_single(0, 0.0, true, &palette);
        let bolt_zero = changed_in(&zero, &zero_charging, SAT_W, BOLT_RECT);
        assert!(bolt_zero > 0, "{theme}: bolt at 0%");
        assert_eq!(top(&zero), top(&zero_charging), "{theme}: 0% track only");
        for bad in [f32::NAN, f32::INFINITY, -0.5] {
            let frame = render_single(0, bad, false, &palette);
            assert!(premul_ok(&frame), "{theme}: invalid level {bad}");
            assert_eq!(frame, zero, "{theme}: {bad} must render like 0.0");
        }
    }
}

#[test]
fn battery_tile_text_fits_without_overflow_ja_and_en() {
    let mut fonts = FontCache::new();
    let tile_text_right = 176.0 - 4.0;
    let pct_width = fonts.measure_text(FontRole::UiMedium, 22.0, "100%");
    assert!(pct_width > 0.0, "100% width must be measurable");
    assert!(100.0 + pct_width <= tile_text_right, "percent overflow");
    for lang in [Language::Ja, Language::En] {
        let s = strings(lang);
        let mut labels = vec![
            s.device_hmd.clone(),
            s.device_left_hand.clone(),
            s.device_right_hand.clone(),
        ];
        labels.extend((1..=13).map(|n| format!("T{n}")));
        for label in &labels {
            let width = fonts.measure_text(FontRole::UiMedium, 16.0, label);
            assert!(width > 0.0, "{lang:?} {label}: zero width");
            let fits = 100.0 + width <= tile_text_right;
            assert!(fits, "{lang:?} {label} overflow");
        }
    }
}

#[test]
fn battery_scrollbar_appears_only_above_six_devices() {
    let palette = palette_with("charcoal", false, 1.0);
    let empty = render(&snap_present(0), &palette);
    let six = render(&snap_present(6), &palette);
    let eight = render(&snap_present(8), &palette);
    assert!(premul_ok(&empty) && premul_ok(&six) && premul_ok(&eight));
    assert!(rect_has_visible(&six, SAT_W, (20, 18, 176, 120)));
    assert!(rect_has_visible(&eight, SAT_W, (20, 18, 176, 120)));
    let bar_six = changed_in(&empty, &six, SAT_W, SCROLLBAR_RECT);
    assert_eq!(bar_six, 0, "six devices: no bar");
    let bar_eight = changed_in(&six, &eight, SAT_W, SCROLLBAR_RECT);
    assert!(bar_eight > 0, "eight devices: bar");
}
