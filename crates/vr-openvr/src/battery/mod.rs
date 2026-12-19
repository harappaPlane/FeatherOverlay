mod query;

use arrayvec::ArrayVec;
use domain::{DeviceBattery, DeviceRole, MAX_TRACKED_DEVICES};

use crate::battery::query::query_openvr_batteries;
pub use crate::battery::query::sanitize_battery_sample;
use crate::context::VrContext;
use crate::openvr_capi::{
    TRACKED_CONTROLLER_ROLE_LEFT_HAND, TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
    TRACKED_DEVICE_CLASS_CONTROLLER, TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
    TRACKED_DEVICE_CLASS_HMD,
};

/// Minimum allowed battery polling interval (seconds).
pub const MIN_BATTERY_POLL_SECS: u32 = 5;

/// Maximum allowed battery polling interval (seconds).
pub const MAX_BATTERY_POLL_SECS: u32 = 60;

/// Maximum number of generic trackers that may reserve battery display slots.
pub const MAX_TRACKER_BATTERIES: u8 = (MAX_TRACKED_DEVICES - 3) as u8;

/// Battery status paired with its OpenVR tracked device index and logical role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackedDeviceBattery {
    pub device_index: u32,
    pub role: DeviceRole,
    pub battery: DeviceBattery,
}

/// Raw tracked-device sample queried from OpenVR (or supplied by unit tests).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawDeviceBattery {
    pub device_index: u32,
    pub device_class: i32,
    pub controller_role: i32,
    pub provides_battery: bool,
    pub level: f32,
    pub is_charging: bool,
}

/// Low-frequency throttled battery poller for HMD, controllers, and trackers.
#[derive(Debug, Clone)]
pub struct BatteryPoller {
    poll_interval_ms: u64,
    last_poll_ms: Option<u64>,
    cached: ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES>,
}

impl BatteryPoller {
    /// Creates a new poller with `poll_interval_secs` clamped to `[5, 60]`.
    #[must_use]
    pub fn new(poll_interval_secs: u32) -> Self {
        let clamped = poll_interval_secs.clamp(MIN_BATTERY_POLL_SECS, MAX_BATTERY_POLL_SECS);
        Self {
            poll_interval_ms: u64::from(clamped) * 1000,
            last_poll_ms: None,
            cached: ArrayVec::new(),
        }
    }

    /// Updates the polling interval (clamped to `[5, 60]` seconds).
    pub fn set_interval_secs(&mut self, secs: u32) {
        let clamped = secs.clamp(MIN_BATTERY_POLL_SECS, MAX_BATTERY_POLL_SECS);
        self.poll_interval_ms = u64::from(clamped) * 1000;
    }

    /// Returns the configured polling interval in milliseconds.
    #[must_use]
    pub const fn interval_ms(&self) -> u64 {
        self.poll_interval_ms
    }

    /// Returns `true` if a poll should execute at `now_ms`.
    #[must_use]
    pub fn should_poll(&self, now_ms: u64) -> bool {
        match self.last_poll_ms {
            None => true,
            Some(last) => now_ms.saturating_sub(last) >= self.poll_interval_ms,
        }
    }

    /// Returns the cached battery entries from the most recent poll.
    #[must_use]
    pub fn cached(&self) -> &ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES> {
        &self.cached
    }

    /// Polls using a caller-supplied fetcher when the throttle interval has elapsed.
    ///
    /// Useful for unit testing throttling and slot mapping without SteamVR hardware.
    pub fn poll_with<F>(&mut self, now_ms: u64, mut fetch: F) -> &[TrackedDeviceBattery]
    where
        F: FnMut(&mut ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES>),
    {
        if self.should_poll(now_ms) {
            self.cached.clear();
            fetch(&mut self.cached);
            self.last_poll_ms = Some(now_ms);
        }
        &self.cached
    }

    /// Queries OpenVR tracked devices if the polling interval has elapsed.
    pub fn poll(&mut self, ctx: &VrContext, now_ms: u64) -> &[TrackedDeviceBattery] {
        let sys_ptr = ctx.system_fn();
        self.poll_with(now_ms, |out| {
            // SAFETY: `sys_ptr` is valid for the lifetime of `ctx`.
            unsafe { query_openvr_batteries(sys_ptr, out) };
        })
    }

    /// Maps cached entries into the fixed-size `FrameInput::batteries` array.
    ///
    /// Slot layout: `0 = Hmd`, `1 = LeftController`, `2 = RightController`, `3..8 = Trackers`.
    #[must_use]
    pub fn to_frame_batteries(&self) -> [DeviceBattery; MAX_TRACKED_DEVICES] {
        let mut arr = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        for entry in &self.cached {
            let slot = match entry.role {
                DeviceRole::Hmd => 0,
                DeviceRole::LeftController => 1,
                DeviceRole::RightController => 2,
                DeviceRole::Tracker(n) => 3 + usize::from(n),
            };
            if slot < MAX_TRACKED_DEVICES {
                arr[slot] = entry.battery;
            }
        }
        arr
    }
}

/// Classifies an OpenVR device class + controller role into a domain [`DeviceRole`].
#[must_use]
pub const fn classify_device_role(
    device_class: i32,
    controller_role: i32,
    tracker_ordinal: u8,
) -> Option<DeviceRole> {
    match device_class {
        TRACKED_DEVICE_CLASS_HMD => Some(DeviceRole::Hmd),
        TRACKED_DEVICE_CLASS_CONTROLLER => match controller_role {
            TRACKED_CONTROLLER_ROLE_LEFT_HAND => Some(DeviceRole::LeftController),
            TRACKED_CONTROLLER_ROLE_RIGHT_HAND => Some(DeviceRole::RightController),
            _ => None,
        },
        TRACKED_DEVICE_CLASS_GENERIC_TRACKER => Some(DeviceRole::Tracker(tracker_ordinal)),
        _ => None,
    }
}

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
