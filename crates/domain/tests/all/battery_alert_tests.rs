use domain::{
    BatteryAlertTracker, DeviceBattery, DeviceRole, LOW_BATTERY_CLEAR_THRESHOLD,
    LOW_BATTERY_TRIGGER_THRESHOLD, MAX_TRACKED_DEVICES, ToastKind, WristToast,
    device_role_for_slot,
};

fn battery(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

fn empty_batteries() -> [DeviceBattery; MAX_TRACKED_DEVICES] {
    [DeviceBattery::default(); MAX_TRACKED_DEVICES]
}

fn assert_single_toast(toasts: &[WristToast], expected_role: DeviceRole, expected_percent: u8) {
    assert_eq!(toasts.len(), 1);
    assert_eq!(
        toasts[0].kind,
        ToastKind::LowBattery {
            role: expected_role,
            percent: expected_percent,
        }
    );
}

#[test]
fn trigger_hysteresis_blocks_retrigger_until_clear_threshold() {
    assert_eq!(LOW_BATTERY_TRIGGER_THRESHOLD, 0.20);
    assert_eq!(LOW_BATTERY_CLEAR_THRESHOLD, 0.25);
    let mut tracker = BatteryAlertTracker::new();
    assert_eq!(tracker.notified_mask(), 0);
    let mut bats = empty_batteries();

    // Exactly 0.20 is not strictly below the trigger threshold.
    bats[0] = battery(0.20, false);
    assert!(tracker.evaluate_all(&bats).is_empty());
    assert!(!tracker.is_notified(0));

    // 0.199 fires once (with floored percent 19) and sets the notified bit.
    bats[0] = battery(0.199, false);
    let toasts = tracker.evaluate_all(&bats);
    assert_single_toast(&toasts, DeviceRole::Hmd, 19);
    assert!(tracker.is_notified(0));
    assert_eq!(tracker.notified_mask(), 1);

    // 0.20..0.249 neither re-fires nor clears the latch.
    for level in [0.20_f32, 0.21, 0.249] {
        bats[0] = battery(level, false);
        assert!(tracker.evaluate_all(&bats).is_empty(), "level={level}");
        assert!(tracker.is_notified(0), "level={level} must stay latched");
    }

    // 0.25 exactly clears the latch without firing.
    bats[0] = battery(0.25, false);
    assert!(tracker.evaluate_all(&bats).is_empty());
    assert!(!tracker.is_notified(0));
    assert_eq!(tracker.notified_mask(), 0);

    // Dropping below 0.20 again re-fires.
    bats[0] = battery(0.15, false);
    assert_single_toast(&tracker.evaluate_all(&bats), DeviceRole::Hmd, 15);
    assert!(tracker.is_notified(0));
    assert_eq!(tracker.evaluate_all(&bats).len(), 0);
}

#[test]
fn charging_absent_and_non_finite_levels_never_fire_and_clear_latch() {
    let mut fresh = BatteryAlertTracker::new();
    let mut bats = empty_batteries();
    bats[0] = battery(0.05, true);
    assert!(fresh.evaluate_all(&bats).is_empty());
    assert_eq!(fresh.notified_mask(), 0);

    enum ClearCase {
        Charging,
        Absent,
        Nan,
        PosInf,
        NegInf,
    }
    for case in [
        ClearCase::Charging,
        ClearCase::Absent,
        ClearCase::Nan,
        ClearCase::PosInf,
        ClearCase::NegInf,
    ] {
        let mut tracker = BatteryAlertTracker::new();
        bats[0] = battery(0.10, false);
        assert_eq!(tracker.evaluate_all(&bats).len(), 1);
        assert!(tracker.is_notified(0));

        bats[0] = match case {
            ClearCase::Charging => battery(0.05, true),
            ClearCase::Absent => DeviceBattery {
                present: false,
                level: 0.05,
                is_charging: false,
            },
            ClearCase::Nan => battery(f32::NAN, false),
            ClearCase::PosInf => battery(f32::INFINITY, false),
            ClearCase::NegInf => battery(f32::NEG_INFINITY, false),
        };
        assert!(tracker.evaluate_all(&bats).is_empty());
        assert!(!tracker.is_notified(0));

        // Once normal low battery resumes, the cleared slot re-fires exactly once.
        bats[0] = battery(0.12, false);
        assert_eq!(tracker.evaluate_all(&bats).len(), 1);
        assert!(tracker.is_notified(0));
        assert!(tracker.evaluate_all(&bats).is_empty());
    }
}

#[test]
fn all_sixteen_slots_map_to_roles_and_multi_device_triggers_fire_together() {
    let expected_roles = [
        DeviceRole::Hmd,
        DeviceRole::LeftController,
        DeviceRole::RightController,
        DeviceRole::Tracker(0),
        DeviceRole::Tracker(1),
        DeviceRole::Tracker(2),
        DeviceRole::Tracker(3),
        DeviceRole::Tracker(4),
        DeviceRole::Tracker(5),
        DeviceRole::Tracker(6),
        DeviceRole::Tracker(7),
        DeviceRole::Tracker(8),
        DeviceRole::Tracker(9),
        DeviceRole::Tracker(10),
        DeviceRole::Tracker(11),
        DeviceRole::Tracker(12),
    ];
    for (slot, expected) in expected_roles.iter().enumerate() {
        assert_eq!(device_role_for_slot(slot), Some(*expected));
    }
    assert_eq!(device_role_for_slot(MAX_TRACKED_DEVICES), None);

    let mut tracker = BatteryAlertTracker::new();
    let mut bats = empty_batteries();
    for bat in &mut bats {
        *bat = battery(0.15, false);
    }
    let toasts = tracker.evaluate_all(&bats);
    assert_eq!(toasts.len(), MAX_TRACKED_DEVICES);
    for (slot, toast) in toasts.iter().enumerate() {
        assert_eq!(
            toast.kind,
            ToastKind::LowBattery {
                role: expected_roles[slot],
                percent: 15,
            }
        );
        assert!(tracker.is_notified(slot));
    }
    assert!(!tracker.is_notified(MAX_TRACKED_DEVICES));
    assert_eq!(tracker.notified_mask(), 0xFFFF);
    assert!(tracker.evaluate_all(&bats).is_empty());

    // Partial clears release only their own bits, then re-fire on next drop.
    bats[2] = battery(0.40, false);
    bats[5] = battery(f32::NAN, false);
    assert!(tracker.evaluate_all(&bats).is_empty());
    assert!(!tracker.is_notified(2) && !tracker.is_notified(5));
    assert_eq!(tracker.notified_mask(), !((1_u16 << 2) | (1_u16 << 5)));

    bats[2] = battery(0.19, false);
    bats[5] = battery(0.05, false);
    let retriggered = tracker.evaluate_all(&bats);
    assert_eq!(retriggered.len(), 2);
    assert_eq!(
        retriggered[0].kind,
        ToastKind::LowBattery {
            role: DeviceRole::RightController,
            percent: 19,
        }
    );
    assert_eq!(
        retriggered[1].kind,
        ToastKind::LowBattery {
            role: DeviceRole::Tracker(2),
            percent: 5,
        }
    );
    assert_eq!(tracker.notified_mask(), 0xFFFF);

    // `evaluate` returns the first newly triggered toast in slot order.
    let mut single = BatteryAlertTracker::new();
    let mut only_one = empty_batteries();
    only_one[4] = battery(0.08, false);
    assert_eq!(
        single.evaluate(&only_one),
        Some(WristToast::low_battery(DeviceRole::Tracker(1), 8))
    );
    assert_eq!(single.evaluate(&only_one), None);
}
