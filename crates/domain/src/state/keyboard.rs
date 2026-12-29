use glam::Vec2;

use crate::commands::CommandBuffer;
use crate::keyboard_layout::{KeyDef, KeyKind, KeyboardLayout};
use crate::types::{Hand, KeyVisualState, KeyboardLayoutKind};

use super::helpers::hand_idx;
pub use super::keyboard_types::{ModifierSlot, PressedKey, StickyState};
pub(super) use super::keyboard_types::{emit_key, emit_redraw};

const ALT_SCANCODE: u16 = 0x38;
const HANKAKU_SCANCODE: u16 = 0x29;

/// VR keyboard per-hand hover, 2-key rollover, and Sticky/chorded modifier state machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyboardState {
    pub hovered_keys: [Option<u8>; 2],
    pub pressed_keys: [Option<PressedKey>; 2],
    pub shift: ModifierSlot,
    pub ctrl: ModifierSlot,
    pub alt: ModifierSlot,
    pub win: ModifierSlot,
}

impl KeyboardState {
    /// Returns the visual state of `key_idx` for differential keycap rendering.
    ///
    /// Priority: `Pressed` > `OneShot` / `Locked` > `Hovered` > `Normal`.
    #[must_use]
    pub fn key_visual_state(&self, key_idx: u8) -> KeyVisualState {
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
        if self.hovered_keys[0] == Some(key_idx) || self.hovered_keys[1] == Some(key_idx) {
            KeyVisualState::Hovered
        } else {
            KeyVisualState::Normal
        }
    }

    pub(super) fn is_held_scancode_on_other_hand(
        &self,
        hand: Hand,
        scancode: u16,
        extended: bool,
        layout_kind: KeyboardLayoutKind,
    ) -> bool {
        self.pressed_keys[hand_idx(hand.other())].is_some_and(|pk| {
            let is_held = matches!(pk.kind, KeyKind::Normal)
                || (matches!(pk.kind, KeyKind::ImeToggle)
                    && layout_kind == KeyboardLayoutKind::Jis);
            is_held && pk.scancode == scancode && pk.extended == extended
        })
    }

    fn other_hand_holds_us_ime(&self, hand: Hand) -> bool {
        self.pressed_keys[hand_idx(hand.other())]
            .is_some_and(|pk| matches!(pk.kind, KeyKind::ImeToggle))
    }

    /// Updates hovered keycap highlight for `hand` when pointing at the keyboard overlay.
    pub fn update_hover_for_hand(
        &mut self,
        hand: Hand,
        layout: KeyboardLayout,
        uv: Option<Vec2>,
        out: &mut CommandBuffer,
    ) {
        let next = uv.and_then(|p| layout.hit_test(p)).map(|(idx, _)| idx);
        let hi = hand_idx(hand);
        let prev = self.hovered_keys[hi];
        if next == prev {
            return;
        }
        let prev_vis = prev.map(|idx| self.key_visual_state(idx));
        let next_vis = next.map(|idx| self.key_visual_state(idx));
        self.hovered_keys[hi] = next;
        if let (Some(idx), Some(before)) = (prev, prev_vis) {
            let after = self.key_visual_state(idx);
            if after != before {
                emit_redraw(idx, after, out);
            }
        }
        if let (Some(idx), Some(before)) = (next, next_vis) {
            let after = self.key_visual_state(idx);
            if after != before {
                emit_redraw(idx, after, out);
            }
        }
    }

    /// Handles trigger press on a keycap (`Normal`, `Modifier`, or `ImeToggle`) for `hand`.
    pub fn press_key_for_hand(
        &mut self,
        hand: Hand,
        key: &KeyDef,
        layout_kind: KeyboardLayoutKind,
        out: &mut CommandBuffer,
    ) {
        let hi = hand_idx(hand);
        if self.pressed_keys[hi].is_some() {
            self.release_key_for_hand(hand, layout_kind, out);
        }
        let pressed = PressedKey {
            key_idx: key.id,
            scancode: key.scancode,
            extended: key.extended,
            kind: key.kind,
        };
        match key.kind {
            KeyKind::Modifier(mod_key) => {
                self.toggle_modifier_for_hand(hand, mod_key, key, out);
                self.pressed_keys[hi] = Some(pressed);
            }
            KeyKind::ImeToggle if layout_kind == KeyboardLayoutKind::Us => {
                self.mark_held_modifiers_chord_used();
                if !self.other_hand_holds_us_ime(hand) {
                    let wrap_alt = self.alt.state == StickyState::Off;
                    if wrap_alt {
                        emit_key(ALT_SCANCODE, false, true, out);
                    }
                    emit_key(HANKAKU_SCANCODE, false, true, out);
                    emit_key(HANKAKU_SCANCODE, false, false, out);
                    if wrap_alt {
                        emit_key(ALT_SCANCODE, false, false, out);
                    }
                }
                let prev_vis = self.key_visual_state(key.id);
                self.pressed_keys[hi] = Some(pressed);
                if prev_vis != KeyVisualState::Pressed {
                    emit_redraw(key.id, KeyVisualState::Pressed, out);
                }
            }
            KeyKind::Normal | KeyKind::ImeToggle => {
                self.mark_held_modifiers_chord_used();
                if !self.is_held_scancode_on_other_hand(
                    hand,
                    key.scancode,
                    key.extended,
                    layout_kind,
                ) {
                    emit_key(key.scancode, key.extended, true, out);
                }
                let prev_vis = self.key_visual_state(key.id);
                self.pressed_keys[hi] = Some(pressed);
                if prev_vis != KeyVisualState::Pressed {
                    emit_redraw(key.id, KeyVisualState::Pressed, out);
                }
            }
        }
    }

    /// Releases the key held by `hand` (if any) and auto-releases unheld `OneShot` modifiers.
    pub fn release_key_for_hand(
        &mut self,
        hand: Hand,
        layout_kind: KeyboardLayoutKind,
        out: &mut CommandBuffer,
    ) {
        let Some(pk) = self.pressed_keys[hand_idx(hand)].take() else {
            return;
        };
        match pk.kind {
            KeyKind::Modifier(mod_key) => {
                let other_holds = self.pressed_keys[hand_idx(hand.other())]
                    .is_some_and(|pk| pk.kind == KeyKind::Modifier(mod_key));
                if let Some(rel_idx) = self.finish_modifier_hold(hand, mod_key, other_holds, out)
                    && rel_idx != pk.key_idx
                {
                    emit_redraw(rel_idx, self.key_visual_state(rel_idx), out);
                }
                emit_redraw(pk.key_idx, self.key_visual_state(pk.key_idx), out);
            }
            KeyKind::ImeToggle if layout_kind == KeyboardLayoutKind::Us => {
                emit_redraw(pk.key_idx, self.key_visual_state(pk.key_idx), out);
                self.release_oneshot_modifiers(out);
            }
            KeyKind::Normal | KeyKind::ImeToggle => {
                if !self.is_held_scancode_on_other_hand(hand, pk.scancode, pk.extended, layout_kind)
                {
                    emit_key(pk.scancode, pk.extended, false, out);
                }
                emit_redraw(pk.key_idx, self.key_visual_state(pk.key_idx), out);
                self.release_oneshot_modifiers(out);
            }
        }
    }
}
