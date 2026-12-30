use arrayvec::ArrayVec;

use crate::types::{DeviceBattery, DeviceRole, MAX_TRACKED_DEVICES, WristToast};

pub const LOW_BATTERY_TRIGGER_THRESHOLD: f32 = 0.20;
pub const LOW_BATTERY_CLEAR_THRESHOLD: f32 = 0.25;

#[must_use]
pub const fn device_role_for_slot(slot: usize) -> Option<DeviceRole> {
    match slot {
        0 => Some(DeviceRole::Hmd),
        1 => Some(DeviceRole::LeftController),
        2 => Some(DeviceRole::RightController),
        3..=15 => Some(DeviceRole::Tracker((slot - 3) as u8)),
        _ => None,
    }
}

/// Hysteresis tracker for low-battery wrist toast notifications (max 16 slots).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatteryAlertTracker {
    notified_mask: u16,
}

fn low_battery_level(battery: DeviceBattery) -> Option<f32> {
    if !battery.present || !battery.level.is_finite() {
        return None;
    }
    let level = battery.level.clamp(0.0, 1.0);
    if battery.is_charging || level >= LOW_BATTERY_CLEAR_THRESHOLD {
        None
    } else {
        Some(level)
    }
}

impl BatteryAlertTracker {
    #[must_use]
    pub const fn new() -> Self {
        Self { notified_mask: 0 }
    }

    #[must_use]
    pub const fn notified_mask(&self) -> u16 {
        self.notified_mask
    }

    #[must_use]
    pub const fn is_notified(&self, slot: usize) -> bool {
        slot < MAX_TRACKED_DEVICES && (self.notified_mask & (1u16 << slot)) != 0
    }

    /// Evaluates all 16 battery slots and returns newly triggered low-battery toasts.
    pub fn evaluate_all(
        &mut self,
        batteries: &[DeviceBattery; MAX_TRACKED_DEVICES],
    ) -> ArrayVec<WristToast, MAX_TRACKED_DEVICES> {
        let mut toasts = ArrayVec::new();
        let mut mask = self.notified_mask;
        for (slot, &battery) in batteries.iter().enumerate() {
            let bit = 1u16 << slot;
            let Some(level) = low_battery_level(battery) else {
                mask &= !bit;
                continue;
            };
            if level < LOW_BATTERY_TRIGGER_THRESHOLD && (mask & bit) == 0 {
                mask |= bit;
                if let Some(role) = device_role_for_slot(slot) {
                    let percent = (level * 100.0).floor() as u8;
                    toasts.push(WristToast::low_battery(role, percent));
                }
            }
        }
        self.notified_mask = mask;
        toasts
    }

    /// Evaluates all slots for hysteresis clears, latching and returning only the
    /// first newly triggered low-battery toast in slot order.
    pub fn evaluate(
        &mut self,
        batteries: &[DeviceBattery; MAX_TRACKED_DEVICES],
    ) -> Option<WristToast> {
        let mut first = None;
        let mut mask = self.notified_mask;
        for (slot, &battery) in batteries.iter().enumerate() {
            let bit = 1u16 << slot;
            let Some(level) = low_battery_level(battery) else {
                mask &= !bit;
                continue;
            };
            if first.is_none() && level < LOW_BATTERY_TRIGGER_THRESHOLD && (mask & bit) == 0 {
                mask |= bit;
                if let Some(role) = device_role_for_slot(slot) {
                    let percent = (level * 100.0).floor() as u8;
                    first = Some(WristToast::low_battery(role, percent));
                }
            }
        }
        self.notified_mask = mask;
        first
    }
}
