use crate::common;

use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppState, BatteryAlertTracker, DeviceBattery, DeviceRole, FrameInput,
    LOW_BATTERY_CLEAR_THRESHOLD, LOW_BATTERY_TRIGGER_THRESHOLD, MAX_TRACKED_DEVICES,
    MAX_WRIST_TOASTS, ToastKind, WRIST_TOAST_VISIBLE_SLOTS, WristToast, WristToastList,
    device_role_for_slot, new_command_buffer,
};

#[test]
fn fifo_queue_capacity_sixteen_evicts_oldest_and_resets_scroll() {
    let mut list = WristToastList::new();
    assert!(list.is_empty());
    assert_eq!(list.len(), 0);
    assert_eq!(list.max_scroll(), 0);
    assert_eq!(list.entry_at(0).map(|e| e.toast), None);

    let mut toasts = Vec::new();
    let mut ids = Vec::new();
    for i in 1..=MAX_WRIST_TOASTS {
        let toast = WristToast::notice(&format!("toast-{i}"));
        list.push(toast);
        toasts.push(toast);
        assert_eq!(list.len(), i);
        assert_eq!(list.entry_at(0).map(|e| e.toast), Some(toast));
        let id = list.entry_at(0).expect("newest entry").id;
        assert!(!ids.contains(&id), "toast ids must be unique");
        ids.push(id);
    }
    assert_eq!(
        list.max_scroll(),
        MAX_WRIST_TOASTS - WRIST_TOAST_VISIBLE_SLOTS
    );
    let visible = list.visible_entries();
    assert_eq!(visible[0].map(|e| e.toast), Some(toasts[15]));
    assert_eq!(visible[1].map(|e| e.toast), Some(toasts[14]));
    assert_eq!(visible[2].map(|e| e.toast), Some(toasts[13]));

    assert!(list.scroll_by(5));
    assert_eq!(list.scroll_row(), 5);
    let seventeenth = WristToast::notice("toast-17");
    list.push(seventeenth);
    assert_eq!(list.len(), MAX_WRIST_TOASTS);
    assert_eq!(list.scroll_row(), 0, "overflow push resets scroll_row");
    assert_eq!(list.entry_at(0).map(|e| e.toast), Some(seventeenth));
    assert_eq!(
        list.entry_at(MAX_WRIST_TOASTS - 1).map(|e| e.toast),
        Some(toasts[1]),
        "oldest remaining item must be second-oldest"
    );
    assert_eq!(list.entry_at(MAX_WRIST_TOASTS).map(|e| e.toast), None);
    let visible = list.visible_entries();
    assert_eq!(visible[0].map(|e| e.toast), Some(seventeenth));
    assert_eq!(visible[1].map(|e| e.toast), Some(toasts[15]));
    assert_eq!(visible[2].map(|e| e.toast), Some(toasts[14]));
}

#[test]
fn dismiss_visible_slot_scrolled_and_unscrolled_clamps_scroll() {
    let mut small = WristToastList::new();
    let small_items: Vec<WristToast> = (1..=5)
        .map(|i| WristToast::notice(&format!("s{i}")))
        .collect();
    for &toast in &small_items {
        small.push(toast);
    }
    assert_eq!(small.max_scroll(), 2);
    assert!(small.dismiss_visible_slot(0));
    assert_eq!(small.len(), 4);
    assert_eq!(small.entry_at(0).map(|e| e.toast), Some(small_items[3]));
    assert_eq!(small.entry_at(3).map(|e| e.toast), Some(small_items[0]));
    assert!(!small.dismiss_visible_slot(3), "slot >= 3 is not visible");
    assert!(small.dismiss_visible_slot(2));
    assert_eq!(small.len(), 3);
    assert_eq!(small.entry_at(2).map(|e| e.toast), Some(small_items[0]));

    let mut list = WristToastList::new();
    let items: Vec<WristToast> = (1..=8)
        .map(|i| WristToast::notice(&format!("t{i}")))
        .collect();
    for &toast in &items {
        list.push(toast);
    }
    assert_eq!(list.max_scroll(), 5);
    assert!(list.scroll_by(100));
    assert_eq!(list.scroll_row(), 5);
    assert!(!list.scroll_by(1));
    assert!(!list.scroll_by(i32::MAX));
    assert_eq!(list.scroll_row(), 5);
    let visible = list.visible_entries();
    assert_eq!(visible[0].map(|e| e.toast), Some(items[2]));
    assert_eq!(visible[1].map(|e| e.toast), Some(items[1]));
    assert_eq!(visible[2].map(|e| e.toast), Some(items[0]));

    assert!(list.dismiss_visible_slot(1));
    assert_eq!(list.len(), 7);
    assert_eq!(list.max_scroll(), 4);
    assert_eq!(list.scroll_row(), 4, "scroll clamps after dismissal");
    assert_eq!(list.entry_at(4).map(|e| e.toast), Some(items[3]));
    assert_eq!(list.entry_at(6).map(|e| e.toast), Some(items[0]));
    assert!(list.scroll_by(-100));
    assert_eq!(list.scroll_row(), 0);
    assert!(!list.scroll_by(i32::MIN));
    assert!(!list.scroll_by(0));

    let mut empty = WristToastList::new();
    assert!(!empty.dismiss_visible_slot(0));
    assert!(!empty.clear_all());
    assert!(!empty.scroll_by(1));
    assert_eq!(empty.max_scroll(), 0);
}

#[test]
fn clear_all_empties_and_no_auto_expire_after_long_time() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    let toast = WristToast::low_battery(DeviceRole::Hmd, 15);
    let mut frame = FrameInput {
        now_ms: 120,
        dt_secs: 1.0 / 90.0,
        left,
        right: ray_missing_all(),
        incoming_toast: Some(toast),
        ..Default::default()
    };
    state.tick(&frame, &cfg, &mut cmds);
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(toast)
    );
    frame.incoming_toast = None;
    for _ in 0..10 {
        frame.now_ms += 600_000;
        state.tick(&frame, &cfg, &mut cmds);
        assert_eq!(state.wrist.toast_list.len(), 1);
        assert_eq!(
            state.wrist.toast_list.entry_at(0).map(|e| e.toast),
            Some(toast)
        );
    }
    assert!(state.wrist.toast_list.clear_all());
    assert!(state.wrist.toast_list.is_empty());
    assert!(!state.wrist.toast_list.clear_all());
}

#[test]
fn battery_alert_tracker_sixteen_slots_hysteresis_and_u16_mask() {
    assert_eq!(MAX_TRACKED_DEVICES, 16);
    assert_eq!(device_role_for_slot(3), Some(DeviceRole::Tracker(0)));
    assert_eq!(device_role_for_slot(15), Some(DeviceRole::Tracker(12)));
    assert_eq!(device_role_for_slot(16), None);
    let mut tracker = BatteryAlertTracker::new();
    let mask: u16 = tracker.notified_mask();
    assert_eq!(mask, 0);

    let battery = |level: f32, is_charging: bool| DeviceBattery {
        present: true,
        level,
        is_charging,
    };
    let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    bats[15] = battery(0.19, false);
    let toasts = tracker.evaluate_all(&bats);
    assert_eq!(toasts.len(), 1);
    assert_eq!(
        toasts[0].kind,
        ToastKind::LowBattery {
            role: DeviceRole::Tracker(12),
            percent: 19,
        }
    );
    assert_eq!(tracker.notified_mask(), 1_u16 << 15);
    assert!(tracker.is_notified(15));

    for level in [LOW_BATTERY_TRIGGER_THRESHOLD, 0.249_f32] {
        bats[15] = battery(level, false);
        assert!(tracker.evaluate_all(&bats).is_empty(), "level={level}");
        assert!(tracker.is_notified(15));
        assert_eq!(tracker.notified_mask(), 1_u16 << 15);
    }
    bats[15] = battery(LOW_BATTERY_CLEAR_THRESHOLD, false);
    assert!(tracker.evaluate_all(&bats).is_empty());
    assert!(!tracker.is_notified(15));
    assert_eq!(tracker.notified_mask(), 0);

    for bat in &mut bats {
        *bat = battery(0.08, false);
    }
    let toasts = tracker.evaluate_all(&bats);
    assert_eq!(toasts.len(), MAX_TRACKED_DEVICES);
    assert_eq!(tracker.notified_mask(), 0xFFFF);
    assert!(tracker.is_notified(15));
    assert!(!tracker.is_notified(16));

    bats[15] = battery(0.05, true);
    assert!(tracker.evaluate_all(&bats).is_empty());
    assert!(!tracker.is_notified(15));
    assert_eq!(tracker.notified_mask(), 0x7FFF);
    bats[15] = battery(f32::NAN, false);
    assert!(tracker.evaluate_all(&bats).is_empty());
    assert!(!tracker.is_notified(15));
    assert_eq!(tracker.notified_mask(), 0x7FFF);
}
