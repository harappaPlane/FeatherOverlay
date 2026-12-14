use arrayvec::ArrayVec;
use domain::{DeviceRole, MAX_TRACKED_DEVICES};
use vr_openvr::battery::{
    BatteryPoller, RawDeviceBattery, TrackedDeviceBattery, collect_battery_entries,
};
use vr_openvr::openvr_capi::{
    TRACKED_CONTROLLER_ROLE_INVALID, TRACKED_CONTROLLER_ROLE_LEFT_HAND,
    TRACKED_CONTROLLER_ROLE_RIGHT_HAND, TRACKED_DEVICE_CLASS_CONTROLLER,
    TRACKED_DEVICE_CLASS_GENERIC_TRACKER, TRACKED_DEVICE_CLASS_HMD,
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
fn non_battery_trackers_are_skipped_without_creating_slot_gaps() {
    let devices = [
        raw_dev(0, TRACKED_DEVICE_CLASS_HMD, 0, true, 0.95, false),
        raw_dev(
            1,
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_LEFT_HAND,
            true,
            0.80,
            false,
        ),
        raw_dev(
            2,
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
            true,
            0.70,
            true,
        ),
        // Non-battery tracker must be skipped without incrementing tracker_ordinal.
        raw_dev(
            3,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            false,
            0.0,
            false,
        ),
        // First battery-capable tracker must land at Tracker(0) -> frame slot 3.
        raw_dev(4, TRACKED_DEVICE_CLASS_GENERIC_TRACKER, 0, true, 0.65, true),
        // Second non-battery tracker skipped as well.
        raw_dev(
            5,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            false,
            0.0,
            false,
        ),
        // Second battery-capable tracker must land at Tracker(1) -> frame slot 4.
        raw_dev(
            6,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            true,
            0.40,
            false,
        ),
    ];

    let mut poller = BatteryPoller::new(10);
    poller.poll_with(1_000, |out| collect_battery_entries(devices, out));

    assert_eq!(poller.cached().len(), 5);
    assert_eq!(poller.cached()[3].device_index, 4);
    assert_eq!(poller.cached()[3].role, DeviceRole::Tracker(0));
    assert_eq!(poller.cached()[4].device_index, 6);
    assert_eq!(poller.cached()[4].role, DeviceRole::Tracker(1));

    let slots = poller.to_frame_batteries();
    assert!(slots[0].present && (slots[0].level - 0.95).abs() < 1e-6);
    assert!(slots[1].present && (slots[1].level - 0.80).abs() < 1e-6);
    assert!(slots[2].present && (slots[2].level - 0.70).abs() < 1e-6 && slots[2].is_charging);
    assert!(slots[3].present && (slots[3].level - 0.65).abs() < 1e-6 && slots[3].is_charging);
    assert!(slots[4].present && (slots[4].level - 0.40).abs() < 1e-6 && !slots[4].is_charging);
    assert!(!slots[5].present);
}

#[test]
fn collect_battery_entries_clamps_levels_filters_invalid_roles_and_respects_capacity() {
    let devices = [
        // Controller with invalid hand role must be ignored.
        raw_dev(
            1,
            TRACKED_DEVICE_CLASS_CONTROLLER,
            TRACKED_CONTROLLER_ROLE_INVALID,
            true,
            0.5,
            false,
        ),
        raw_dev(
            2,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            true,
            -0.5,
            false,
        ),
        raw_dev(3, TRACKED_DEVICE_CLASS_GENERIC_TRACKER, 0, true, 1.5, false),
        raw_dev(
            4,
            TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
            0,
            true,
            f32::NAN,
            false,
        ),
    ];

    let mut out: ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES> = ArrayVec::new();
    collect_battery_entries(devices, &mut out);
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].role, DeviceRole::Tracker(0));
    assert_eq!(out[0].battery.level, 0.0);
    assert_eq!(out[1].role, DeviceRole::Tracker(1));
    assert_eq!(out[1].battery.level, 1.0);
    assert_eq!(out[2].role, DeviceRole::Tracker(2));
    assert_eq!(out[2].battery.level, 0.0);

    // Overflow beyond MAX_TRACKED_DEVICES stops cleanly without panicking.
    let many =
        (0..16_u32).map(|i| raw_dev(i, TRACKED_DEVICE_CLASS_GENERIC_TRACKER, 0, true, 0.5, false));
    out.clear();
    collect_battery_entries(many, &mut out);
    assert_eq!(out.len(), MAX_TRACKED_DEVICES);
}
