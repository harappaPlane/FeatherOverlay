/// Polls OS keyboard lock toggle states (`CapsLock`, `NumLock`, `ScrollLock`) with zero allocations.
#[must_use]
pub fn poll_keyboard_lock_states() -> domain::KeyboardLockStates {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL,
    };
    // SAFETY: `GetKeyState` is a pure read-only Win32 query with no pointer arguments.
    unsafe {
        domain::KeyboardLockStates {
            caps_lock: (GetKeyState(i32::from(VK_CAPITAL.0)) & 1) != 0,
            num_lock: (GetKeyState(i32::from(VK_NUMLOCK.0)) & 1) != 0,
            scroll_lock: (GetKeyState(i32::from(VK_SCROLL.0)) & 1) != 0,
        }
    }
}
