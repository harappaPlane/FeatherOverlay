use arrayvec::ArrayVec;
use domain::{DeviceBattery, DeviceRole, MAX_TRACKED_DEVICES};

use crate::context::VrContext;
use crate::openvr_capi::{
    K_UN_MAX_TRACKED_DEVICE_COUNT, PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT,
    PROP_DEVICE_IS_CHARGING_BOOL, PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL,
    TRACKED_CONTROLLER_ROLE_LEFT_HAND, TRACKED_CONTROLLER_ROLE_RIGHT_HAND,
    TRACKED_DEVICE_CLASS_CONTROLLER, TRACKED_DEVICE_CLASS_GENERIC_TRACKER,
    TRACKED_DEVICE_CLASS_HMD, TRACKED_PROP_SUCCESS, TrackedDeviceIndex_t, VR_IVRSystem_FnTable,
};

/// Minimum allowed battery polling interval (seconds).
pub const MIN_BATTERY_POLL_SECS: u32 = 5;

/// Maximum allowed battery polling interval (seconds).
pub const MAX_BATTERY_POLL_SECS: u32 = 60;

/// Battery status paired with its OpenVR tracked device index and logical role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackedDeviceBattery {
    pub device_index: u32,
    pub role: DeviceRole,
    pub battery: DeviceBattery,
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

unsafe fn query_openvr_batteries(
    sys_ptr: *const VR_IVRSystem_FnTable,
    out: &mut ArrayVec<TrackedDeviceBattery, MAX_TRACKED_DEVICES>,
) {
    // SAFETY: Caller guarantees `sys_ptr` points to a valid `VR_IVRSystem_FnTable`.
    let sys = unsafe { &*sys_ptr };
    let (
        Some(is_connected),
        Some(get_class),
        Some(get_role),
        Some(get_bool_prop),
        Some(get_float_prop),
    ) = (
        sys.IsTrackedDeviceConnected,
        sys.GetTrackedDeviceClass,
        sys.GetControllerRoleForTrackedDeviceIndex,
        sys.GetBoolTrackedDeviceProperty,
        sys.GetFloatTrackedDeviceProperty,
    )
    else {
        return;
    };

    let mut tracker_ordinal: u8 = 0;
    for idx in 0..K_UN_MAX_TRACKED_DEVICE_COUNT {
        if out.is_full() {
            break;
        }
        let dev_idx = idx as TrackedDeviceIndex_t;
        // SAFETY: Valid OpenVR device index in `0..64`.
        if !unsafe { is_connected(dev_idx) } {
            continue;
        }
        let dev_class = unsafe { get_class(dev_idx) };
        let ctrl_role = if dev_class == TRACKED_DEVICE_CLASS_CONTROLLER {
            unsafe { get_role(dev_idx) }
        } else {
            0
        };
        let Some(role) = classify_device_role(dev_class, ctrl_role, tracker_ordinal) else {
            continue;
        };
        if matches!(role, DeviceRole::Tracker(_)) {
            tracker_ordinal = tracker_ordinal.saturating_add(1);
        }

        let mut err = TRACKED_PROP_SUCCESS;
        let has_battery =
            unsafe { get_bool_prop(dev_idx, PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL, &mut err) };
        if err != TRACKED_PROP_SUCCESS || !has_battery {
            continue;
        }

        let mut lvl_err = TRACKED_PROP_SUCCESS;
        let raw_level =
            unsafe { get_float_prop(dev_idx, PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT, &mut lvl_err) };
        let level = if lvl_err == TRACKED_PROP_SUCCESS && raw_level.is_finite() {
            raw_level.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut chg_err = TRACKED_PROP_SUCCESS;
        let is_charging =
            unsafe { get_bool_prop(dev_idx, PROP_DEVICE_IS_CHARGING_BOOL, &mut chg_err) }
                && chg_err == TRACKED_PROP_SUCCESS;

        out.push(TrackedDeviceBattery {
            device_index: dev_idx,
            role,
            battery: DeviceBattery {
                present: true,
                level,
                is_charging,
            },
        });
    }
}
