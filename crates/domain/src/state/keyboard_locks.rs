use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyDef, KeyKind, KeyboardLayout, LockKey};
use crate::types::{KeyVisualState, KeyboardLockStates};

use super::keyboard::{KeyboardState, StickyState, emit_redraw};

impl KeyboardState {
    /// Returns `true` when the Sticky Shift modifier is active (`OneShot` or `Locked`).
    #[must_use]
    pub fn is_shift_active(&self) -> bool {
        self.shift.state != StickyState::Off
    }

    /// Returns `true` when the OS reports `lock` as active.
    #[must_use]
    pub fn is_lock_active(&self, lock: LockKey) -> bool {
        match lock {
            LockKey::CapsLock => self.os_locks.caps_lock,
            LockKey::NumLock => self.os_locks.num_lock,
            LockKey::ScrollLock => self.os_locks.scroll_lock,
        }
    }

    fn visual_state_inner(&self, key_idx: u8, lock: Option<LockKey>) -> KeyVisualState {
        for pk in self.pressed_keys.into_iter().flatten() {
            if pk.key_idx == key_idx && !matches!(pk.kind, KeyKind::Modifier(_)) {
                return KeyVisualState::Pressed;
            }
        }
        for slot in [self.shift, self.ctrl, self.alt, self.win] {
            if let Some((idx, _, _)) = slot.active
                && idx == key_idx
            {
                return match slot.state {
                    StickyState::OneShot => KeyVisualState::OneShot,
                    StickyState::Locked => KeyVisualState::Locked,
                    StickyState::Off => KeyVisualState::Normal,
                };
            }
        }
        if let Some(lock_key) = lock
            && self.is_lock_active(lock_key)
        {
            return KeyVisualState::ToggleActive;
        }
        if self.hovered_keys[0] == Some(key_idx) || self.hovered_keys[1] == Some(key_idx) {
            KeyVisualState::Hovered
        } else {
            KeyVisualState::Normal
        }
    }

    /// Returns the visual state of `key` including OS lock indicators.
    ///
    /// Priority: `Pressed` > `OneShot` / `Locked` > `ToggleActive` > `Hovered` > `Normal`.
    #[must_use]
    pub fn key_visual_state_for(&self, key: &KeyDef) -> KeyVisualState {
        let lock = match key.kind {
            KeyKind::Lock(l) => Some(l),
            _ => None,
        };
        self.visual_state_inner(key.id, lock)
    }

    /// Returns the visual state of `key_idx` without layout metadata.
    ///
    /// Priority: `Pressed` > `OneShot` / `Locked` > `Hovered` > `Normal`.
    #[must_use]
    pub fn key_visual_state(&self, key_idx: u8) -> KeyVisualState {
        self.visual_state_inner(key_idx, None)
    }

    /// Resolves the visual state of `key_idx` using the layout key metadata.
    #[must_use]
    pub fn key_visual_state_in_layout(
        &self,
        layout: KeyboardLayout,
        key_idx: u8,
    ) -> KeyVisualState {
        layout.key_by_id(key_idx).map_or_else(
            || self.key_visual_state(key_idx),
            |k| self.key_visual_state_for(k),
        )
    }

    /// Synchronizes polled OS lock indicators and emits differential redraw commands.
    pub fn sync_os_locks(
        &mut self,
        layout: KeyboardLayout,
        locks: KeyboardLockStates,
        keyboard_visible: bool,
        out: &mut CommandBuffer,
    ) {
        let prev = self.os_locks;
        self.os_locks = locks;
        if !keyboard_visible || prev == locks {
            return;
        }
        if prev.caps_lock != locks.caps_lock {
            out.push(AppCommand::RedrawKeyboardFull);
            return;
        }
        for key in layout.keys() {
            let changed = match key.kind {
                KeyKind::Lock(LockKey::NumLock) => prev.num_lock != locks.num_lock,
                KeyKind::Lock(LockKey::ScrollLock) => prev.scroll_lock != locks.scroll_lock,
                _ => false,
            };
            if changed {
                emit_redraw(key.id, self.key_visual_state_for(key), out);
            }
        }
    }
}
