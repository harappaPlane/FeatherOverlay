use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::INPUT;

use crate::error::PlatformResult;
use crate::input::builder::InputBatch;
use crate::input::send_input_slice;
use crate::input::tracker::{InputTracker, LEFT_BTN_MASK, MAX_TRACKED_KEYS, RIGHT_BTN_MASK};

const KEY_PRESENT_BIT: u32 = 1 << 17;
const KEY_EXTENDED_BIT: u32 = 1 << 16;

static EMERGENCY_MOUSE_MASK: AtomicU8 = AtomicU8::new(0);
static EMERGENCY_KEYS: [AtomicU32; MAX_TRACKED_KEYS] =
    [const { AtomicU32::new(0) }; MAX_TRACKED_KEYS];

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

/// Atomically releases all OS-accepted pressed mouse buttons and keys recorded
/// in the global lock-free emergency state. Safe to invoke from a panic hook.
///
/// Returns the number of release events inserted by Windows (`0` if none or on error).
pub fn emergency_release_all_inputs() -> u32 {
    emergency_release_all_inputs_with(send_input_slice).unwrap_or(0)
}

/// Testable hook for [`emergency_release_all_inputs`].
pub fn emergency_release_all_inputs_with<F>(dispatch: F) -> PlatformResult<u32>
where
    F: FnOnce(&[INPUT]) -> PlatformResult<u32>,
{
    let mouse_mask = EMERGENCY_MOUSE_MASK.swap(0, Ordering::AcqRel);
    let mut batch = InputBatch::new();

    if (mouse_mask & LEFT_BTN_MASK) != 0 {
        let _ = batch.push_mouse_button(MouseBtn::Left, false);
    }
    if (mouse_mask & RIGHT_BTN_MASK) != 0 {
        let _ = batch.push_mouse_button(MouseBtn::Right, false);
    }
    for slot in &EMERGENCY_KEYS {
        let raw = slot.swap(0, Ordering::AcqRel);
        if let Some((scancode, extended)) = decode_key(raw) {
            let _ = batch.push_key_scancode(scancode, extended, false);
        }
    }

    if batch.is_empty() {
        return Ok(0);
    }
    dispatch(batch.as_slice())
}
