use arrayvec::ArrayVec;
use domain::MAX_TRACKED_DEVICES;

use crate::battery::{
    RawDeviceBattery, TrackedDeviceBattery, classify_device_role, collect_battery_entries,
};
use crate::openvr_capi::{
    K_UN_MAX_TRACKED_DEVICE_COUNT, PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT,
    PROP_DEVICE_IS_CHARGING_BOOL, PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL,
    TRACKED_DEVICE_CLASS_CONTROLLER, TRACKED_PROP_SUCCESS, TrackedDeviceIndex_t,
    VR_IVRSystem_FnTable,
};

/// Validates a raw OpenVR battery sample and clamps it into `[0.0, 1.0]`.
#[must_use]
pub fn sanitize_battery_sample(
    has_battery_ok: bool,
    level_ok: bool,
    raw_level: f32,
) -> Option<f32> {
    if has_battery_ok && level_ok && raw_level.is_finite() {
        Some(raw_level.clamp(0.0, 1.0))
    } else {
        None
    }
}

pub(crate) unsafe fn query_openvr_batteries(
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

    let samples = (0..K_UN_MAX_TRACKED_DEVICE_COUNT).filter_map(|idx| {
        let dev_idx = idx as TrackedDeviceIndex_t;
        // SAFETY: Valid OpenVR device index in `0..64`.
        if !unsafe { is_connected(dev_idx) } {
            return None;
        }
        let device_class = unsafe { get_class(dev_idx) };
        let controller_role = if device_class == TRACKED_DEVICE_CLASS_CONTROLLER {
            unsafe { get_role(dev_idx) }
        } else {
            0
        };
        classify_device_role(device_class, controller_role, 0)?;

        let mut err = TRACKED_PROP_SUCCESS;
        let has_battery =
            unsafe { get_bool_prop(dev_idx, PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL, &mut err) };
        if err != TRACKED_PROP_SUCCESS || !has_battery {
            return Some(RawDeviceBattery {
                device_index: dev_idx,
                device_class,
                controller_role,
                provides_battery: false,
                level: 0.0,
                is_charging: false,
            });
        }

        let mut lvl_err = TRACKED_PROP_SUCCESS;
        let raw_level =
            unsafe { get_float_prop(dev_idx, PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT, &mut lvl_err) };
        let Some(level) = sanitize_battery_sample(
            err == TRACKED_PROP_SUCCESS && has_battery,
            lvl_err == TRACKED_PROP_SUCCESS,
            raw_level,
        ) else {
            return Some(RawDeviceBattery {
                device_index: dev_idx,
                device_class,
                controller_role,
                provides_battery: false,
                level: 0.0,
                is_charging: false,
            });
        };

        let mut chg_err = TRACKED_PROP_SUCCESS;
        let is_charging =
            unsafe { get_bool_prop(dev_idx, PROP_DEVICE_IS_CHARGING_BOOL, &mut chg_err) }
                && chg_err == TRACKED_PROP_SUCCESS;

        Some(RawDeviceBattery {
            device_index: dev_idx,
            device_class,
            controller_role,
            provides_battery: true,
            level,
            is_charging,
        })
    });

    collect_battery_entries(samples, out);
}
