use crate::commands::CommandBuffer;
use crate::config::KeyboardConfig;
use crate::keyboard_layout::{KeyDef, KeyKind};
use crate::types::Hand;

use super::helpers::hand_idx;
use super::keyboard::{KeyboardState, emit_key};
use super::keyboard_types::KeyRepeatState;

impl KeyboardState {
    /// Arms OS-style key repeat for a newly pressed normal key.
    pub(super) fn arm_repeat(
        &mut self,
        hand: Hand,
        key: &KeyDef,
        now_ms: u64,
        cfg: &KeyboardConfig,
    ) {
        if !cfg.repeat_enabled {
            self.repeat = None;
            return;
        }
        if key.kind != KeyKind::Normal {
            return;
        }
        let delay = cfg.repeat_delay_ms.clamp(100, 2000);
        self.repeat = Some(KeyRepeatState {
            hand,
            key_idx: key.id,
            scancode: key.scancode,
            extended: key.extended,
            next_repeat_ms: now_ms.saturating_add(delay),
        });
    }

    /// Clears any active key-repeat schedule.
    pub(super) fn clear_repeat(&mut self) {
        self.repeat = None;
    }

    /// Clears the key-repeat schedule only when it belongs to `hand`.
    pub(super) fn clear_repeat_for_hand(&mut self, hand: Hand) {
        if self.repeat.is_some_and(|r| r.hand == hand) {
            self.repeat = None;
        }
    }

    /// Emits at most one `KEYDOWN` repeat per tick while the scheduled key stays held.
    pub(super) fn tick_repeat(
        &mut self,
        now_ms: u64,
        cfg: &KeyboardConfig,
        out: &mut CommandBuffer,
    ) -> Option<Hand> {
        if !cfg.repeat_enabled {
            self.repeat = None;
            return None;
        }
        let mut rep = self.repeat?;
        let still_held = self.pressed_keys[hand_idx(rep.hand)]
            .is_some_and(|pk| pk.key_idx == rep.key_idx && pk.kind == KeyKind::Normal);
        if !still_held {
            self.repeat = None;
            return None;
        }
        if now_ms < rep.next_repeat_ms {
            return None;
        }
        emit_key(rep.scancode, rep.extended, true, out);
        let interval = cfg.repeat_interval_ms.clamp(20, 500);
        let next = rep.next_repeat_ms.saturating_add(interval);
        rep.next_repeat_ms = if next <= now_ms {
            now_ms.saturating_add(interval)
        } else {
            next
        };
        self.repeat = Some(rep);
        Some(rep.hand)
    }
}
