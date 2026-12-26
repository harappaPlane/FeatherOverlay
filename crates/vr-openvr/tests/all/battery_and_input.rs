use domain::{DeviceBattery, DeviceRole, MAX_TRACKED_DEVICES};
use vr_openvr::battery::{
    BatteryPoller, MAX_BATTERY_POLL_SECS, MIN_BATTERY_POLL_SECS, TrackedDeviceBattery,
    classify_device_role,
};
use vr_openvr::input::{
    ACTION_SET_GLOBAL, ACTION_SET_OVERLAY_ACTIVE, PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE,
    build_active_action_sets,
};
use vr_openvr::openvr_capi::{
    INVALID_ACTION_SET_HANDLE, INVALID_INPUT_VALUE_HANDLE, TRACKED_CONTROLLER_ROLE_INVALID,
    TRACKED_CONTROLLER_ROLE_LEFT_HAND, TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
    TRACKED_DEVICE_CLASS_CONTROLLER, TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
    TRACKED_DEVICE_CLASS_HMD, TRACKED_DEVICE_CLASS_INVALID,
};

fn sample_battery(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

#[test]
fn battery_poller_clamps_interval_and_throttles_polls() {
    let low = BatteryPoller::new(1);
    assert_eq!(low.interval_ms(), u64::from(MIN_BATTERY_POLL_SECS) * 1000);

    let high = BatteryPoller::new(999);
    assert_eq!(high.interval_ms(), u64::from(MAX_BATTERY_POLL_SECS) * 1000);

    let mut poller = BatteryPoller::new(15);
    assert_eq!(poller.interval_ms(), 15_000);
    assert!(poller.should_poll(0));

    let mut fetch_count = 0_u32;
    poller.poll_with(1_000, |out| {
        fetch_count += 1;
        out.push(TrackedDeviceBattery {
            device_index: 0,
            role: DeviceRole::Hmd,
            battery: sample_battery(0.85, false),
        });
    });
    assert_eq!(fetch_count, 1);
    assert_eq!(poller.cached().len(), 1);

    // Before 15_000ms elapsed (at 15_999ms): must skip fetch and preserve cached data.
    assert!(!poller.should_poll(15_999));
    let skipped = poller.poll_with(15_999, |out| {
        fetch_count += 1;
        out.push(TrackedDeviceBattery {
            device_index: 0,
            role: DeviceRole::Hmd,
            battery: sample_battery(0.10, true),
        });
    });
    assert_eq!(fetch_count, 1);
    assert!((skipped[0].battery.level - 0.85).abs() < 1e-6);

    // At exact boundary (1_000 + 15_000 = 16_000ms): must poll and update cache.
    assert!(poller.should_poll(16_000));
    let updated = poller.poll_with(16_000, |out| {
        fetch_count += 1;
        out.push(TrackedDeviceBattery {
            device_index: 0,
            role: DeviceRole::Hmd,
            battery: sample_battery(0.90, true),
        });
    });
    assert_eq!(fetch_count, 2);
    assert!((updated[0].battery.level - 0.90).abs() < 1e-6);
    assert!(updated[0].battery.is_charging);

    // Reducing interval allows immediate poll once elapsed > new interval.
    poller.set_interval_secs(5);
    assert_eq!(poller.interval_ms(), 5_000);
    assert!(!poller.should_poll(20_999));
    assert!(poller.should_poll(21_000));
}

#[test]
fn battery_poller_respects_max_tracked_devices_and_slot_mapping() {
    let mut poller = BatteryPoller::new(10);
    poller.poll_with(500, |out| {
        out.push(TrackedDeviceBattery {
            device_index: 0,
            role: DeviceRole::Hmd,
            battery: sample_battery(1.0, true),
        });
        out.push(TrackedDeviceBattery {
            device_index: 1,
            role: DeviceRole::LeftController,
            battery: sample_battery(0.75, false),
        });
        out.push(TrackedDeviceBattery {
            device_index: 2,
            role: DeviceRole::RightController,
            battery: sample_battery(0.50, false),
        });
        for i in 0..13_u8 {
            out.push(TrackedDeviceBattery {
                device_index: 3 + u32::from(i),
                role: DeviceRole::Tracker(i),
                battery: sample_battery(0.1 * f32::from(i + 1), false),
            });
        }
        assert!(out.is_full());
        assert_eq!(out.len(), MAX_TRACKED_DEVICES);
    });

    let mapped = poller.to_frame_batteries();
    assert!(mapped[0].present && (mapped[0].level - 1.0).abs() < 1e-6);
    assert!(mapped[1].present && (mapped[1].level - 0.75).abs() < 1e-6);
    assert!(mapped[2].present && (mapped[2].level - 0.50).abs() < 1e-6);
    for (idx, item) in mapped.iter().enumerate().take(MAX_TRACKED_DEVICES).skip(3) {
        assert!(item.present);
        let expected = 0.1 * ((idx - 2) as f32);
        assert!((item.level - expected).abs() < 1e-6);
    }

    // Out-of-range tracker ordinal (13 maps to slot 16, outside `0..16`) must be ignored.
    poller.poll_with(20_000, |out| {
        out.push(TrackedDeviceBattery {
            device_index: 10,
            role: DeviceRole::Tracker(13),
            battery: sample_battery(0.42, false),
        });
    });
    let overflow_mapped = poller.to_frame_batteries();
    assert!(overflow_mapped.iter().all(|b| !b.present));
}

#[test]
fn device_role_classification_and_two_tier_action_sets() {
    assert_eq!(
        classify_device_role(TRACKED_DEVICE_CLASS_HMD, 0, 0),
        Some(DeviceRole::Hmd)
    );
    assert_eq!(
        classify_device_role(
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_LEFT_HAND,
            0
        ),
        Some(DeviceRole::LeftController)
    );
    assert_eq!(
        classify_device_role(
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
            0
        ),
        Some(DeviceRole::RightController)
    );
    assert_eq!(
        classify_device_role(
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_INVALID,
            0
        ),
        None
    );
    assert_eq!(
        classify_device_role(TRACKED_DEVICE_CLASS_GENERIC_TRACKER, 0, 2),
        Some(DeviceRole::Tracker(2))
    );
    assert_eq!(
        classify_device_role(TRACKED_DEVICE_CLASS_INVALID, 0, 0),
        None
    );

    assert_eq!(ACTION_SET_GLOBAL, c"/actions/global");
    assert_eq!(ACTION_SET_OVERLAY_ACTIVE, c"/actions/overlay_active");
    assert_eq!(PRIORITY_GLOBAL, 0);
    assert_eq!(PRIORITY_OVERLAY_ACTIVE, 0x0100_0000);

    let idle_sets = build_active_action_sets(11, 22, false);
    assert_eq!(idle_sets.len(), 1);
    assert_eq!(idle_sets[0].ulActionSet, 11);
    assert_eq!(idle_sets[0].nPriority, 0);
    assert_eq!(
        idle_sets[0].ulRestrictedToDevice,
        INVALID_INPUT_VALUE_HANDLE
    );
    assert_eq!(idle_sets[0].ulSecondaryActionSet, INVALID_ACTION_SET_HANDLE);

    let active_sets = build_active_action_sets(11, 22, true);
    assert_eq!(active_sets.len(), 2);
    assert_eq!(active_sets[0].ulActionSet, 11);
    assert_eq!(active_sets[0].nPriority, 0);
    assert_eq!(active_sets[1].ulActionSet, 22);
    assert_eq!(active_sets[1].nPriority, 0x0100_0000);
}
