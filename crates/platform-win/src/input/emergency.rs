use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::INPUT;

use crate::error::{PlatformError, PlatformResult};
use crate::input::builder::InputBatch;
use crate::input::send_input_slice_raw;
use crate::input::tracker::{InputTracker, LEFT_BTN_MASK, MAX_TRACKED_KEYS, RIGHT_BTN_MASK};

const KEY_PRESENT_BIT: u32 = 1 << 17;
const KEY_EXTENDED_BIT: u32 = 1 << 16;

static EMERGENCY_MOUSE_MASK: AtomicU8 = AtomicU8::new(0);
static EMERGENCY_KEYS: [AtomicU32; MAX_TRACKED_KEYS] =
    [const { AtomicU32::new(0) }; MAX_TRACKED_KEYS];

/// Outcome of an emergency release attempt, including partial dispatch and build errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmergencyReleaseReport {
    /// Number of release events accepted by Windows (`0` on error or when nothing was held).
    pub released: u32,
    /// Number of release events queued for dispatch.
    pub total: u32,
    /// Number of release events that could not be queued because the batch was full.
    pub dropped: u32,
    /// Underlying `SendInput` failure if dispatch failed.
    pub error: Option<PlatformError>,
}

#[inline]
const fn encode_key(scancode: u16, extended: bool) -> u32 {
    KEY_PRESENT_BIT | ((extended as u32) << 16) | (scancode as u32)
}

#[inline]
const fn decode_key(raw: u32) -> Option<(u16, bool)> {
    if (raw & KEY_PRESENT_BIT) == 0 {
        return None;
    }
    let scancode = (raw & 0xFFFF) as u16;
    let extended = (raw & KEY_EXTENDED_BIT) != 0;
    Some((scancode, extended))
}

/// Synchronizes the lock-free global emergency-release state with `tracker`.
pub(crate) fn sync_emergency_state(tracker: &InputTracker) {
    EMERGENCY_MOUSE_MASK.store(tracker.pressed_mouse_mask(), Ordering::Release);
    let keys = tracker.pressed_keys();
    for (i, slot) in EMERGENCY_KEYS.iter().enumerate() {
        let encoded = keys
            .get(i)
            .map_or(0, |&(scancode, extended)| encode_key(scancode, extended));
        slot.store(encoded, Ordering::Release);
    }
}

/// Drains the global emergency state into a release batch without logging or allocation.
fn build_emergency_batch() -> (InputBatch, u32) {
    let mouse_mask = EMERGENCY_MOUSE_MASK.swap(0, Ordering::AcqRel);
    let mut batch = InputBatch::new();
    let mut dropped = 0u32;

    if (mouse_mask & LEFT_BTN_MASK) != 0 && !batch.push_mouse_button(MouseBtn::Left, false) {
        dropped += 1;
    }
    if (mouse_mask & RIGHT_BTN_MASK) != 0 && !batch.push_mouse_button(MouseBtn::Right, false) {
        dropped += 1;
    }
    for slot in &EMERGENCY_KEYS {
        let raw = slot.swap(0, Ordering::AcqRel);
        if let Some((scancode, extended)) = decode_key(raw)
            && !batch.push_key_scancode(scancode, extended, false)
        {
            dropped += 1;
        }
    }
    (batch, dropped)
}

/// Atomically releases all OS-accepted pressed mouse buttons and keys recorded
/// in the global lock-free emergency state. Safe to invoke from a panic hook.
///
/// Returns the number of release events inserted by Windows (`0` if none or on error).
pub fn emergency_release_all_inputs() -> u32 {
    emergency_release_all_inputs_checked().released
}

/// Panic-safe emergency release returning a structured report with error details.
pub fn emergency_release_all_inputs_checked() -> EmergencyReleaseReport {
    let (batch, dropped) = build_emergency_batch();
    let total = batch.as_slice().len() as u32;
    if total == 0 {
        return EmergencyReleaseReport {
            released: 0,
            total: 0,
            dropped,
            error: None,
        };
    }
    match send_input_slice_raw(batch.as_slice()) {
        Ok(released) => EmergencyReleaseReport {
            released,
            total,
            dropped,
            error: None,
        },
        Err(error) => EmergencyReleaseReport {
            released: 0,
            total,
            dropped,
            error: Some(error),
        },
    }
}

/// Testable hook for [`emergency_release_all_inputs`].
pub fn emergency_release_all_inputs_with<F>(dispatch: F) -> PlatformResult<u32>
where
    F: FnOnce(&[INPUT]) -> PlatformResult<u32>,
{
    let (batch, _dropped) = build_emergency_batch();
    if batch.is_empty() {
        return Ok(0);
    }
    dispatch(batch.as_slice())
}

#[cfg(test)]
#[path = "emergency_tests.rs"]
mod tests;
