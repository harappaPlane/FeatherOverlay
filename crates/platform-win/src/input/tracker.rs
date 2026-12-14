use arrayvec::ArrayVec;
use domain::MouseBtn;

use crate::input::builder::InputBatch;

/// Maximum number of simultaneously tracked pressed hardware scancodes.
pub const MAX_TRACKED_KEYS: usize = 32;

const LEFT_BTN_MASK: u8 = 0b01;
const RIGHT_BTN_MASK: u8 = 0b10;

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
            if !self.pressed_keys.contains(&entry) {
                let _ = self.pressed_keys.try_push(entry);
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

    /// Drains all tracked pressed mouse buttons and keys into `batch` as release
    /// (`UP`) `INPUT` events.
    pub fn drain_release_inputs(&mut self, batch: &mut InputBatch) {
        if (self.mouse_mask & LEFT_BTN_MASK) != 0 {
            let _ = batch.push_mouse_button(MouseBtn::Left, false);
        }
        if (self.mouse_mask & RIGHT_BTN_MASK) != 0 {
            let _ = batch.push_mouse_button(MouseBtn::Right, false);
        }
        self.mouse_mask = 0;

        for &(scancode, extended) in &self.pressed_keys {
            let _ = batch.push_key_scancode(scancode, extended, false);
        }
        self.pressed_keys.clear();
    }
}
