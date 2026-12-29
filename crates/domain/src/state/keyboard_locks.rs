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

    /// Returns the visual state of `key` including OS lock indicators.
    #[must_use]
    pub fn key_visual_state_for(&self, key: &KeyDef) -> KeyVisualState {
        if let Some((idx, _, _, kind)) = self.pressed_key
            && idx == key.id
            && !matches!(kind, KeyKind::Modifier(_))
        {
            return KeyVisualState::Pressed;
        }
        for slot in [self.shift, self.ctrl, self.alt, self.win] {
            if let Some((idx, _, _)) = slot.active
                && idx == key.id
            {
                return match slot.state {
                    StickyState::OneShot => KeyVisualState::OneShot,
                    StickyState::Locked => KeyVisualState::Locked,
                    StickyState::Off => KeyVisualState::Normal,
                };
            }
        }
        if let KeyKind::Lock(lock) = key.kind
            && self.is_lock_active(lock)
        {
            return KeyVisualState::ToggleActive;
        }
        if self.hovered_key == Some(key.id) {
            KeyVisualState::Hovered
        } else {
            KeyVisualState::Normal
        }
    }

    /// Returns the visual state of `key_idx` without layout metadata.
    #[must_use]
    pub fn key_visual_state(&self, key_idx: u8) -> KeyVisualState {
        if let Some((idx, _, _, kind)) = self.pressed_key
            && idx == key_idx
            && !matches!(kind, KeyKind::Modifier(_))
        {
            return KeyVisualState::Pressed;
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
        if self.hovered_key == Some(key_idx) {
            KeyVisualState::Hovered
        } else {
            KeyVisualState::Normal
        }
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
