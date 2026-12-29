use domain::{KeyDef, KeyKind, KeyVisualState, KeyboardLockStates, LockKey};

use super::KeyboardRenderer;

const fn is_lock_active(lock: LockKey, locks: KeyboardLockStates) -> bool {
    match lock {
        LockKey::CapsLock => locks.caps_lock,
        LockKey::NumLock => locks.num_lock,
        LockKey::ScrollLock => locks.scroll_lock,
    }
}

pub(super) fn effective_state(
    key: &KeyDef,
    state: KeyVisualState,
    os_locks: KeyboardLockStates,
) -> KeyVisualState {
    if state == KeyVisualState::Normal
        && let KeyKind::Lock(lock) = key.kind
        && is_lock_active(lock, os_locks)
    {
        KeyVisualState::ToggleActive
    } else {
        state
    }
}

impl KeyboardRenderer {
    /// Updates visual modifier/lock state used for label casing and lock highlighting.
    pub fn set_visual_modifiers(
        &mut self,
        shift_active: bool,
        caps_active: bool,
        os_locks: KeyboardLockStates,
    ) {
        self.shift_active = shift_active;
        self.caps_active = caps_active;
        self.os_locks = os_locks;
    }

    /// Returns whether visual Shift is active.
    #[must_use]
    pub const fn shift_active(&self) -> bool {
        self.shift_active
    }

    /// Returns whether visual CapsLock is active.
    #[must_use]
    pub const fn caps_active(&self) -> bool {
        self.caps_active
    }

    /// Returns the last polled OS lock indicator states.
    #[must_use]
    pub const fn os_locks(&self) -> KeyboardLockStates {
        self.os_locks
    }
}
