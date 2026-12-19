use arrayvec::ArrayVec;
use domain::{DeviceBattery, DeviceRole, MAX_TRACKED_DEVICES};

use crate::openvr_capi::TRACKED_DEVICE_CLASS_GENERIC_TRACKER;

use super::{MAX_TRACKER_BATTERIES, RawDeviceBattery, TrackedDeviceBattery, classify_device_role};

/// Filters raw tracked-device samples and assigns compact tracker ordinals without gaps.
///
/// Trackers that do not provide battery status are skipped before advancing `tracker_ordinal`.
pub fn collect_battery_entries(
    devices: impl IntoIterator<Item = RawDeviceBattery>,
    out: &mut ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES>,
) {
    let mut tracker_ordinal: u8 = 0;
    let mut seen_fixed = [false; 3];
    for dev in devices {
        if out.is_full() {
            break;
        }
        if !dev.provides_battery {
            continue;
        }
        if dev.device_class == TRACKED_DEVICE_CLASS_GENERIC_TRACKER
            && tracker_ordinal >= MAX_TRACKER_BATTERIES
        {
            continue;
        }
        let Some(role) =
            classify_device_role(dev.device_class, dev.controller_role, tracker_ordinal)
        else {
            continue;
        };
        match role {
            DeviceRole::Hmd => {
                if std::mem::replace(&mut seen_fixed[0], true) {
                    continue;
                }
            }
            DeviceRole::LeftController => {
                if std::mem::replace(&mut seen_fixed[1], true) {
                    continue;
                }
            }
            DeviceRole::RightController => {
                if std::mem::replace(&mut seen_fixed[2], true) {
                    continue;
                }
            }
            DeviceRole::Tracker(_) => {
                tracker_ordinal = tracker_ordinal.saturating_add(1);
            }
        }
        let level = if dev.level.is_finite() {
            dev.level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(TrackedDeviceBattery {
            device_index: dev.device_index,
            role,
            battery: DeviceBattery {
                present: true,
                level,
                is_charging: dev.is_charging,
            },
        });
    }
}
