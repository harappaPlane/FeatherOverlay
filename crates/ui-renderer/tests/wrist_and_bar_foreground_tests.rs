mod common;

use common::foreground_support::{
    bar_changed_in, bar_snapshot, present_battery, render_bar, render_wrist_fresh,
};
use common::palette_with;
use common::wrist_support::{changed_in, clock, rect_has_visible, snapshot};
use domain::{
    AppConfig, AppState, DeviceRole, Language, MonitorLayout, MonitorRect,
    QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT, QUICK_SETTINGS_ROW_STRIDE,
    QUICK_SETTINGS_ROW_Y_START, WRIST_TOAST_RECT, WristToast, WristView, battery_detail_row_rect,
    new_command_buffer,
};
use ui_renderer::{DesktopBarRenderSnapshot, FontCache};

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
    assert!(DesktopBarRenderSnapshot::from_state(&state, 99).is_none());
}

#[test]
fn battery_detail_labels_each_present_slot_and_localizes_left_right() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let absent = snapshot(WristView::BatteryDetail, clock(12, 34));
    let absent_frame = render_wrist_fresh(&absent, &palette, &mut fonts);
    let mut ja = absent;
    for bat in ja.batteries.iter_mut().take(4) {
        *bat = present_battery();
    }
    let ja_frame = render_wrist_fresh(&ja, &palette, &mut fonts);
    for slot in 0..4 {
        let (_, row_y, _, _) = battery_detail_row_rect(slot).expect("row rect");
        let label_rect = (24, row_y, 110, 48);
        assert!(
            changed_in(&absent_frame, &ja_frame, label_rect) > 0,
            "slot {slot} left label missing"
        );
    }
    let mut en = ja;
    en.language = Language::En;
    let en_frame = render_wrist_fresh(&en, &palette, &mut fonts);
    for slot in [1usize, 2] {
        let (_, row_y, _, _) = battery_detail_row_rect(slot).expect("row rect");
        assert!(
            changed_in(&ja_frame, &en_frame, (24, row_y, 110, 48)) > 0,
            "slot {slot} left label must differ between Ja and En"
        );
    }
}

#[test]
fn low_battery_toasts_draw_all_roles_and_differ_by_language() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let (rx, ry, rw, rh) = WRIST_TOAST_RECT;
    let toast_rect = (rx, ry, rw, rh);
    let roles = [
        DeviceRole::Hmd,
        DeviceRole::LeftController,
        DeviceRole::RightController,
        DeviceRole::Tracker(0),
    ];
    for role in roles {
        let mut ja = snapshot(WristView::Home, clock(12, 34));
        ja.active_toast = Some(WristToast::low_battery(role, 15));
        let ja_frame = render_wrist_fresh(&ja, &palette, &mut fonts);
        assert!(
            rect_has_visible(&ja_frame, rx, ry, rx + rw, ry + rh),
            "{role:?} toast drew no visible pixels"
        );
        let mut en = ja;
        en.language = Language::En;
        let en_frame = render_wrist_fresh(&en, &palette, &mut fonts);
        assert!(
            changed_in(&ja_frame, &en_frame, toast_rect) > 0,
            "{role:?} toast must differ between Ja and En"
        );
    }
}

#[test]
fn notice_toast_text_changes_pixels_inside_toast_rect() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let (rx, ry, rw, rh) = WRIST_TOAST_RECT;
    let mut empty = snapshot(WristView::Home, clock(12, 34));
    empty.active_toast = Some(WristToast::notice(""));
    let empty_frame = render_wrist_fresh(&empty, &palette, &mut fonts);
    let mut notice = empty;
    notice.active_toast = Some(WristToast::notice("Notice"));
    let notice_frame = render_wrist_fresh(&notice, &palette, &mut fonts);
    assert!(
        changed_in(&empty_frame, &notice_frame, (rx, ry, rw, rh)) > 0,
        "notice toast text must change toast pixels"
    );
}

#[test]
fn desktop_bar_opacity_foreground_localizes_title_and_reflects_percent() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let ja = render_bar(&bar_snapshot(Language::Ja, 100), &palette, &mut fonts);
    let en = render_bar(&bar_snapshot(Language::En, 100), &palette, &mut fonts);
    assert!(
        bar_changed_in(&ja, &en, (32, 380, 200, 32)) > 0,
        "opacity header title must differ between Ja and En"
    );
    let p55 = render_bar(&bar_snapshot(Language::Ja, 55), &palette, &mut fonts);
    assert!(
        bar_changed_in(&p55, &ja, (500, 380, 112, 32)) > 0,
        "opacity percent text must differ between 55 and 100"
    );
    assert!(
        bar_changed_in(&p55, &ja, (32, 412, 576, 52)) > 0,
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
        changed_in(&ja_frame, &en_frame, (16, 86, 140, 60)) > 0,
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
