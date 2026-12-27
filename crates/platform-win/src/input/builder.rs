use arrayvec::ArrayVec;
use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL,
    MOUSEINPUT, VIRTUAL_KEY,
};

pub use crate::input::tracker::{InputTracker, MAX_TRACKED_KEYS};

/// Maximum number of inputs buffered in a single atomic `SendInput` batch.
pub const MAX_INPUT_BATCH: usize = 64;

/// Builds a Win32 `INPUT` for absolute virtual-desktop mouse movement
/// (`MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK`).
#[must_use]
pub fn build_mouse_move_input(abs_x: i32, abs_y: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: abs_x.clamp(0, 65535),
                dy: abs_y.clamp(0, 65535),
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Builds a Win32 `INPUT` for a left or right mouse button press/release.
#[must_use]
pub fn build_mouse_button_input(button: MouseBtn, pressed: bool) -> INPUT {
    let flags: MOUSE_EVENT_FLAGS = match (button, pressed) {
        (MouseBtn::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (MouseBtn::Left, false) => MOUSEEVENTF_LEFTUP,
        (MouseBtn::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (MouseBtn::Right, false) => MOUSEEVENTF_RIGHTUP,
    };

    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Builds a Win32 `INPUT` for vertical mouse wheel scrolling (`MOUSEEVENTF_WHEEL`).
#[must_use]
pub fn build_mouse_wheel_input(delta: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Builds a Win32 `INPUT` for a hardware scancode key press/release.
///
/// Always sets `KEYEVENTF_SCANCODE`, adds `KEYEVENTF_EXTENDEDKEY` when
/// `extended == true`, and adds `KEYEVENTF_KEYUP` when `pressed == false`.
#[must_use]
pub fn build_key_scancode_input(scancode: u16, extended: bool, pressed: bool) -> INPUT {
    let mut flags: KEYBD_EVENT_FLAGS = KEYEVENTF_SCANCODE;
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !pressed {
        flags |= KEYEVENTF_KEYUP;
    }

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: scancode,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Zero-allocation batch of Win32 `INPUT` records sent in a single atomic
/// `SendInput` call (e.g. `MoveMouseAbs` + `MouseButton` in the same tick).
#[derive(Clone, Default)]
pub struct InputBatch {
    items: ArrayVec<INPUT, MAX_INPUT_BATCH>,
}

impl InputBatch {
    /// Creates an empty input batch.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a raw `INPUT` record; returns `false` if the batch is full.
    pub fn push(&mut self, input: INPUT) -> bool {
        self.items.try_push(input).is_ok()
    }

    /// Appends an absolute mouse move record.
    pub fn push_mouse_move(&mut self, abs_x: i32, abs_y: i32) -> bool {
        self.push(build_mouse_move_input(abs_x, abs_y))
    }

    /// Appends a mouse button down/up record.
    pub fn push_mouse_button(&mut self, button: MouseBtn, pressed: bool) -> bool {
        self.push(build_mouse_button_input(button, pressed))
    }

    /// Appends a mouse wheel record.
    pub fn push_mouse_wheel(&mut self, delta: i32) -> bool {
        self.push(build_mouse_wheel_input(delta))
    }

    /// Appends a hardware scancode key down/up record.
    pub fn push_key_scancode(&mut self, scancode: u16, extended: bool, pressed: bool) -> bool {
        self.push(build_key_scancode_input(scancode, extended, pressed))
    }

    /// Returns the queued `INPUT` slice.
    #[must_use]
    pub fn as_slice(&self) -> &[INPUT] {
        &self.items
    }

    /// Returns the number of queued inputs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when no inputs are queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Clears all queued inputs without freeing memory.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns `true` iff this batch contains a single absolute virtual-desktop mouse move
    /// (safe to coalesce with an adjacent queued move-only batch).
    #[must_use]
    pub fn is_move_only(&self) -> bool {
        if self.items.len() != 1 || self.items[0].r#type != INPUT_MOUSE {
            return false;
        }
        // SAFETY: `r#type == INPUT_MOUSE` guarantees the `mi` union arm is initialized.
        let flags = unsafe { self.items[0].Anonymous.mi.dwFlags };
        flags == (MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)
    }
}
