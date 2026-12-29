use crate::common;
use common::foreground_support::{
    bar_changed_in, bar_snapshot, present_battery, render_bar, render_wrist_fresh,
};
use common::frame_support::{changed_in as sat_changed_in, rect_has_visible as sat_has_visible};
use common::palette_with;
use common::wrist_support::{changed_in, clock, snapshot};
use domain::{
    AppConfig, AppState, DeviceBattery, DeviceRole, Language, MAX_TRACKED_DEVICES, MonitorLayout,
    MonitorRect, QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT, QUICK_SETTINGS_ROW_STRIDE,
    QUICK_SETTINGS_ROW_Y_START, ThemePalette, WRIST_TOAST_VISIBLE_SLOTS, WristToast,
    WristToastEntry, WristView, new_command_buffer,
};
use ui_renderer::{
    DesktopBarRenderSnapshot, FontCache, WristBatteryRenderSnapshot, WristBatteryRenderer,
    WristToastRenderSnapshot, WristToastRenderer,
};
const SATELLITE_W: u32 = 424;
const TOAST_CARD_RECT: (u32, u32, u32, u32) = (0, 56, 408, 128);
fn render_battery(
    snap: &WristBatteryRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let mut renderer = WristBatteryRenderer::new();
    let out = renderer.render(snap, palette, fonts);
    assert_eq!((out.width, out.height), (424, 424));
    out.pixels_rgba_pm.to_vec()
}
fn render_toast(
    snap: &WristToastRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let mut renderer = WristToastRenderer::new();
    let out = renderer.render(snap, palette, fonts);
    assert_eq!((out.width, out.height), (424, 468));
    out.pixels_rgba_pm.to_vec()
}
fn toast_with_one(toast: WristToast, language: Language) -> WristToastRenderSnapshot<'static> {
    let mut entries = [None; WRIST_TOAST_VISIBLE_SLOTS];
    entries[0] = Some(WristToastEntry {
        id: 1,
        toast,
        received_at_ms: 0,
    });
    WristToastRenderSnapshot {
        entries,
        windows_cards: [None; WRIST_TOAST_VISIBLE_SLOTS],
        now_ms: 0,
        total_count: 1,
        scroll_row: 0,
        hovered: None,
        pressed: None,
        language,
    }
}
#[test]
fn desktop_bar_snapshot_from_state_matches_window_and_rejects_missing_id() {
    let mut cfg = AppConfig::default();
    cfg.ui.language = Language::En;
    cfg.performance.capture_fps = 60;
    cfg.display.opacity = 0.75;
    let layout = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]);
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    let pose = state.keyboard_pose;
    let id = state.add_window(pose, &mut cmds).expect("window 0");
    assert_eq!(id, 0);
    let snap = DesktopBarRenderSnapshot::from_state(&state, 0).expect("snapshot for window 0");
    assert_eq!(snap.window_id, 0);
    assert_eq!(snap.language, Language::En);
    assert_eq!(snap.fps, 60);
    assert_eq!(snap.opacity_percent, 75);
    assert_eq!(snap.monitor_count, 1);
    assert_eq!(snap.current_monitor_idx, 0);
    assert!(!snap.locked);
    assert!(!snap.settings_open);
    assert!(snap.hovered.is_none());
    assert!(snap.pressed.is_none());
    assert!(!snap.radial_open);
    assert!(snap.radial_selected.is_none());
    assert_eq!(snap.radial_deadzone_px, cfg.input.radial_deadzone_px);
    assert!(DesktopBarRenderSnapshot::from_state(&state, 99).is_none());
}
#[test]
fn battery_satellite_labels_each_present_slot_and_localizes_left_right() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut absent = WristBatteryRenderSnapshot {
        batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
        scroll_row: 0,
        language: Language::Ja,
    };
    let absent_frame = render_battery(&absent, &palette, &mut fonts);
    for bat in absent.batteries.iter_mut().take(4) {
        *bat = present_battery();
    }
    let ja_frame = render_battery(&absent, &palette, &mut fonts);
    let tiles = [(20, 18), (212, 18), (20, 152), (212, 152)];
    for (slot, &(x, y)) in tiles.iter().enumerate() {
        assert!(
            sat_changed_in(&absent_frame, &ja_frame, SATELLITE_W, (x, y, 176, 120)) > 0,
            "slot {slot} tile missing"
        );
    }
    let mut en = absent;
    en.language = Language::En;
    let en_frame = render_battery(&en, &palette, &mut fonts);
    for (slot, (x, y)) in [(1usize, (212, 18)), (2, (20, 152))] {
        assert!(
            sat_changed_in(&ja_frame, &en_frame, SATELLITE_W, (x + 16, y + 12, 140, 36)) > 0,
            "slot {slot} left/right label must differ between Ja and En"
        );
    }
}
#[test]
fn low_battery_toasts_draw_all_roles_and_differ_by_language() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let roles = [
        DeviceRole::Hmd,
        DeviceRole::LeftController,
        DeviceRole::RightController,
        DeviceRole::Tracker(0),
    ];
    for role in roles {
        let ja = toast_with_one(WristToast::low_battery(role, 15), Language::Ja);
        let ja_frame = render_toast(&ja, &palette, &mut fonts);
        assert!(
            sat_has_visible(&ja_frame, SATELLITE_W, TOAST_CARD_RECT),
            "{role:?} toast drew no visible pixels"
        );
        let en = toast_with_one(WristToast::low_battery(role, 15), Language::En);
        let en_frame = render_toast(&en, &palette, &mut fonts);
        assert!(
            sat_changed_in(&ja_frame, &en_frame, SATELLITE_W, TOAST_CARD_RECT) > 0,
            "{role:?} toast must differ between Ja and En"
        );
    }
}
#[test]
fn notice_toast_text_changes_pixels_inside_card_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let empty = toast_with_one(WristToast::notice(""), Language::En);
    let empty_frame = render_toast(&empty, &palette, &mut fonts);
    let notice = toast_with_one(WristToast::notice("Notice"), Language::En);
    let notice_frame = render_toast(&notice, &palette, &mut fonts);
    assert!(
        sat_changed_in(&empty_frame, &notice_frame, SATELLITE_W, TOAST_CARD_RECT) > 0,
        "notice toast text must change card pixels"
    );
}
#[test]
fn desktop_bar_opacity_foreground_localizes_title_and_reflects_percent() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let ja = render_bar(&bar_snapshot(Language::Ja, 100), &palette, &mut fonts);
    let en = render_bar(&bar_snapshot(Language::En, 100), &palette, &mut fonts);
    assert!(
        bar_changed_in(&ja, &en, (32, 204, 200, 52)) > 0,
        "opacity header title must differ between Ja and En"
    );
    let p55 = render_bar(&bar_snapshot(Language::Ja, 55), &palette, &mut fonts);
    assert!(
        bar_changed_in(&p55, &ja, (500, 204, 112, 52)) > 0,
        "opacity percent text must differ between 55 and 100"
    );
    assert!(
        bar_changed_in(&p55, &ja, domain::OPACITY_SLIDER_HIT_PX) > 0,
        "opacity slider must differ between 55 and 100"
    );
}
#[test]
fn quick_settings_back_and_all_row_labels_differ_between_languages() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut ja = snapshot(WristView::QuickSettings, clock(12, 34));
    ja.language = Language::Ja;
    let ja_frame = render_wrist_fresh(&ja, &palette, &mut fonts);
    let mut en = ja;
    en.language = Language::En;
    let en_frame = render_wrist_fresh(&en, &palette, &mut fonts);
    assert!(
        changed_in(&ja_frame, &en_frame, (16, 10, 140, 60)) > 0,
        "back button label must differ between Ja and En"
    );
    for row in 0..QUICK_SETTINGS_ROW_COUNT {
        let y = QUICK_SETTINGS_ROW_Y_START + row as u32 * QUICK_SETTINGS_ROW_STRIDE;
        let label_rect = (24, y, 210, QUICK_SETTINGS_ROW_HEIGHT);
        assert!(
            changed_in(&ja_frame, &en_frame, label_rect) > 0,
            "quick settings row {row} left label must differ between Ja and En"
        );
    }
}
