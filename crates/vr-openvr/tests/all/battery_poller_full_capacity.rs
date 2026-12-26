use arrayvec::ArrayVec;
use domain::{DeviceRole, MAX_TRACKED_DEVICES};
use vr_openvr::battery::{
    BatteryPoller, MAX_TRACKER_BATTERIES, RawDeviceBattery, TrackedDeviceBattery,
    collect_battery_entries,
};
use vr_openvr::openvr_capi::{
    TRACKED_CONTROLLER_ROLE_LEFT_HAND, TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
    TRACKED_DEVICE_CLASS_CONTROLLER, TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
    TRACKED_DEVICE_CLASS_HMD,
};

fn raw_dev(
    device_index: u32,
    device_class: i32,
    controller_role: i32,
    provides_battery: bool,
    level: f32,
    is_charging: bool,
) -> RawDeviceBattery {
    RawDeviceBattery {
        device_index,
        device_class,
        controller_role,
        provides_battery,
        level,
        is_charging,
    }
}

#[test]
fn full_sixteen_device_poller_skips_non_battery_trackers_without_gaps() {
    assert_eq!(MAX_TRACKER_BATTERIES, 13);
    assert_eq!(MAX_TRACKED_DEVICES, 16);

    let mut devices = vec![
        raw_dev(0, TRACKED_DEVICE_CLASS_HMD, 0, true, 0.91, false),
        raw_dev(
            1,
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_LEFT_HAND,
            true,
            0.72,
            false,
        ),
        raw_dev(
            2,
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
            true,
            0.44,
            true,
        ),
    ];
    for i in 0..MAX_TRACKER_BATTERIES {
        // Non-battery trackers must not consume a tracker ordinal.
        devices.push(raw_dev(
            u32::from(i) + 100,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            false,
            0.0,
            false,
        ));
        devices.push(raw_dev(
            u32::from(i) + 3,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            true,
            0.10 + f32::from(i) * 0.05,
            i % 2 == 0,
        ));
    }
    // 14th battery tracker exceeds the tracker cap and must be ignored.
    devices.push(raw_dev(
        99,
        TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
        0,
        true,
        0.99,
        true,
    ));

    let mut poller = BatteryPoller::new(10);
    poller.poll_with(1_000, |out| {
        collect_battery_entries(devices.iter().copied(), out)
    });
    let slots = poller.to_frame_batteries();
    assert_eq!(poller.cached().len(), MAX_TRACKED_DEVICES);
    assert_eq!(poller.cached().len(), 16);
    assert!(slots[0].present && (slots[0].level - 0.91).abs() < 1e-5);
    assert!(slots[1].present && (slots[1].level - 0.72).abs() < 1e-5);
    assert!(slots[2].present && (slots[2].level - 0.44).abs() < 1e-5 && slots[2].is_charging);
    for i in 0..13_usize {
        let slot = 3 + i;
        let expected = 0.10 + i as f32 * 0.05;
        assert!(slots[slot].present, "tracker slot {slot} missing");
        assert!((slots[slot].level - expected).abs() < 1e-5, "slot {slot}");
        assert_eq!(slots[slot].is_charging, i % 2 == 0, "slot {slot} charging");
    }
    assert!(
        slots.iter().all(|b| b.present),
        "no frame slot may stay empty"
    );

    let cached = poller.cached();
    for i in 0..13_u8 {
        let entry = cached
            .iter()
            .find(|e| e.role == DeviceRole::Tracker(i))
            .expect("contiguous tracker ordinal");
        assert_eq!(entry.device_index, u32::from(i) + 3);
    }
    assert!(cached.iter().all(|e| e.device_index != 99));
    assert_eq!(
        cached
            .iter()
            .filter(|e| matches!(e.role, DeviceRole::Tracker(_)))
            .count(),
        13
    );
}

#[test]
fn collect_battery_entries_caps_trackers_at_thirteen() {
    let trackers: Vec<RawDeviceBattery> = (0..14_u32)
        .map(|i| {
            raw_dev(
                20 + i,
                TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
                0,
                true,
                0.5,
                false,
            )
        })
        .collect();
    let mut out: ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES> = ArrayVec::new();
    collect_battery_entries(trackers, &mut out);

    assert_eq!(out.len(), 13);
    for (i, entry) in out.iter().enumerate() {
        assert_eq!(entry.role, DeviceRole::Tracker(i as u8));
        assert_eq!(entry.device_index, 20 + i as u32);
    }
    assert!(out.iter().all(|e| e.device_index != 34));
    assert!(out.iter().all(|e| e.role != DeviceRole::Tracker(13)));
}
