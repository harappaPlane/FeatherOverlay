use arrayvec::ArrayVec;
use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_KEYBOARD, INPUT_MOUSE, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
};

use crate::input::builder::InputBatch;

/// Maximum number of simultaneously tracked pressed hardware scancodes.
pub const MAX_TRACKED_KEYS: usize = 32;

pub(crate) const LEFT_BTN_MASK: u8 = 0b01;
pub(crate) const RIGHT_BTN_MASK: u8 = 0b10;

/// Tracks currently pressed mouse buttons and scancode keys so all stuck inputs
/// can be safely released on hide, `VREvent_Quit`, or `Drop`.
#[derive(Debug, Default, Clone)]
pub struct InputTracker {
    mouse_mask: u8,
    pressed_keys: ArrayVec<(u16, bool), MAX_TRACKED_KEYS>,
}

impl InputTracker {
    /// Creates an empty tracker with no pressed buttons or keys.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a mouse button state change.
    pub fn record_mouse_button(&mut self, button: MouseBtn, pressed: bool) {
        let bit = match button {
            MouseBtn::Left => LEFT_BTN_MASK,
            MouseBtn::Right => RIGHT_BTN_MASK,
        };
        if pressed {
            self.mouse_mask |= bit;
        } else {
            self.mouse_mask &= !bit;
        }
    }

    /// Records a scancode key state change.
    pub fn record_key_scancode(&mut self, scancode: u16, extended: bool, pressed: bool) {
        let entry = (scancode, extended);
        if pressed {
            if !self.pressed_keys.contains(&entry) && self.pressed_keys.try_push(entry).is_err() {
                log::warn!(
                    "[input] tracker key capacity exceeded; dropping key ({scancode}, {extended})"
                );
            }
        } else if let Some(pos) = self.pressed_keys.iter().position(|k| *k == entry) {
            self.pressed_keys.swap_remove(pos);
        }
    }

    /// Returns `true` if any mouse button or key is currently tracked as pressed.
    #[must_use]
    pub fn has_stuck_inputs(&self) -> bool {
        self.mouse_mask != 0 || !self.pressed_keys.is_empty()
    }

    /// Returns the bitmask of pressed mouse buttons (`bit 0 = Left`, `bit 1 = Right`).
    #[must_use]
    pub const fn pressed_mouse_mask(&self) -> u8 {
        self.mouse_mask
    }

    /// Returns the slice of currently pressed `(scancode, extended)` keys.
    #[must_use]
    pub fn pressed_keys(&self) -> &[(u16, bool)] {
        &self.pressed_keys
    }

    /// Applies a single OS-accepted Win32 `INPUT` record to the tracker state.
    pub fn apply_accepted_input(&mut self, input: &INPUT) {
        if input.r#type == INPUT_MOUSE {
            // SAFETY: `r#type == INPUT_MOUSE` selects the `mi` union field.
            let flags = unsafe { input.Anonymous.mi.dwFlags };
            if (flags & MOUSEEVENTF_LEFTDOWN).0 != 0 {
                self.record_mouse_button(MouseBtn::Left, true);
            }
            if (flags & MOUSEEVENTF_LEFTUP).0 != 0 {
                self.record_mouse_button(MouseBtn::Left, false);
            }
            if (flags & MOUSEEVENTF_RIGHTDOWN).0 != 0 {
                self.record_mouse_button(MouseBtn::Right, true);
            }
            if (flags & MOUSEEVENTF_RIGHTUP).0 != 0 {
                self.record_mouse_button(MouseBtn::Right, false);
            }
        } else if input.r#type == INPUT_KEYBOARD {
            // SAFETY: `r#type == INPUT_KEYBOARD` selects the `ki` union field.
            let ki = unsafe { input.Anonymous.ki };
            if (ki.dwFlags & KEYEVENTF_SCANCODE).0 != 0 {
                let extended = (ki.dwFlags & KEYEVENTF_EXTENDEDKEY).0 != 0;
                let pressed = (ki.dwFlags & KEYEVENTF_KEYUP).0 == 0;
                self.record_key_scancode(ki.wScan, extended, pressed);
            }
        }
    }

    /// Pushes release (`UP`) `INPUT` events for all currently pressed mouse buttons
    /// and keys into `batch` without clearing tracker state.
    pub fn collect_release_inputs(&self, batch: &mut InputBatch) {
        if (self.mouse_mask & LEFT_BTN_MASK) != 0 && !batch.push_mouse_button(MouseBtn::Left, false)
        {
            log::warn!("[input] release batch full; dropped Left button release");
        }
        if (self.mouse_mask & RIGHT_BTN_MASK) != 0
            && !batch.push_mouse_button(MouseBtn::Right, false)
        {
            log::warn!("[input] release batch full; dropped Right button release");
        }
        for &(scancode, extended) in &self.pressed_keys {
            if !batch.push_key_scancode(scancode, extended, false) {
                log::warn!(
                    "[input] release batch full; dropped key ({scancode}, {extended}) release"
                );
            }
        }
    }

    /// Drains all tracked pressed mouse buttons and keys into `batch` as release
    /// (`UP`) `INPUT` events and clears tracker state.
    pub fn drain_release_inputs(&mut self, batch: &mut InputBatch) {
        self.collect_release_inputs(batch);
        self.mouse_mask = 0;
        self.pressed_keys.clear();
    }
}
