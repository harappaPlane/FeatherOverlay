use glam::Vec2;

use crate::commands::CommandBuffer;
use crate::keyboard_layout::{KeyDef, KeyKind, KeyboardLayout};
use crate::types::{Hand, KeyVisualState, KeyboardLayoutKind, KeyboardLockStates};

use super::helpers::hand_idx;
pub use super::keyboard_types::{KeyRepeatState, ModifierSlot, PressedKey, StickyState};
pub(super) use super::keyboard_types::{emit_key, emit_redraw};

const ALT_SCANCODE: u16 = 0x38;
const HANKAKU_SCANCODE: u16 = 0x29;
const L_CTRL_SCANCODE: u16 = 0x1D;
const C_SCANCODE: u16 = 0x2E;
const V_SCANCODE: u16 = 0x2F;

/// VR keyboard per-hand hover, 2-key rollover, OS lock, and Sticky/chorded modifier state machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyboardState {
    pub hovered_keys: [Option<u8>; 2],
    pub pressed_keys: [Option<PressedKey>; 2],
    pub shift: ModifierSlot,
    pub ctrl: ModifierSlot,
    pub alt: ModifierSlot,
    pub win: ModifierSlot,
    pub os_locks: KeyboardLockStates,
    pub repeat: Option<KeyRepeatState>,
}

impl KeyboardState {
    pub(super) fn is_held_scancode_on_other_hand(
        &self,
        hand: Hand,
        scancode: u16,
        extended: bool,
        layout_kind: KeyboardLayoutKind,
    ) -> bool {
        self.pressed_keys[hand_idx(hand.other())].is_some_and(|pk| {
            let is_held = matches!(pk.kind, KeyKind::Normal | KeyKind::Lock(_))
                || (matches!(pk.kind, KeyKind::ImeToggle)
                    && layout_kind == KeyboardLayoutKind::Jis);
            is_held && pk.scancode == scancode && pk.extended == extended
        })
    }

    fn other_hand_holds_kind(&self, hand: Hand, kind: KeyKind) -> bool {
        self.pressed_keys[hand_idx(hand.other())].is_some_and(|pk| pk.kind == kind)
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
        let prev_vis = prev.map(|idx| self.key_visual_state_in_layout(layout, idx));
        let next_vis = next.map(|idx| self.key_visual_state_in_layout(layout, idx));
        self.hovered_keys[hi] = next;
        if let (Some(idx), Some(before)) = (prev, prev_vis) {
            let after = self.key_visual_state_in_layout(layout, idx);
            if after != before {
                emit_redraw(idx, after, out);
            }
        }
        if let (Some(idx), Some(before)) = (next, next_vis) {
            let after = self.key_visual_state_in_layout(layout, idx);
            if after != before {
                emit_redraw(idx, after, out);
            }
        }
    }

    /// Handles trigger press on a keycap for `hand`.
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
                if !self.other_hand_holds_kind(hand, KeyKind::ImeToggle) {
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
                self.set_pressed_and_redraw(hi, pressed, out);
            }
            KeyKind::ShortcutCopy | KeyKind::ShortcutPaste => {
                self.mark_held_modifiers_chord_used();
                if !self.other_hand_holds_kind(hand, key.kind) {
                    let target_sc = if matches!(key.kind, KeyKind::ShortcutCopy) {
                        C_SCANCODE
                    } else {
                        V_SCANCODE
                    };
                    let wrap_ctrl = self.ctrl.state == StickyState::Off;
                    if wrap_ctrl {
                        emit_key(L_CTRL_SCANCODE, false, true, out);
                    }
                    emit_key(target_sc, false, true, out);
                    emit_key(target_sc, false, false, out);
                    if wrap_ctrl {
                        emit_key(L_CTRL_SCANCODE, false, false, out);
                    }
                }
                self.set_pressed_and_redraw(hi, pressed, out);
            }
            KeyKind::CloseKeyboard => {}
            KeyKind::Normal | KeyKind::Lock(_) | KeyKind::ImeToggle => {
                self.mark_held_modifiers_chord_used();
                if !self.is_held_scancode_on_other_hand(
                    hand,
                    key.scancode,
                    key.extended,
                    layout_kind,
                ) {
                    emit_key(key.scancode, key.extended, true, out);
                }
                self.set_pressed_and_redraw(hi, pressed, out);
            }
        }
    }

    fn set_pressed_and_redraw(&mut self, hi: usize, pressed: PressedKey, out: &mut CommandBuffer) {
        let prev_vis = self.key_visual_state(pressed.key_idx);
        self.pressed_keys[hi] = Some(pressed);
        if prev_vis != KeyVisualState::Pressed {
            emit_redraw(pressed.key_idx, KeyVisualState::Pressed, out);
        }
    }

    /// Releases the key held by `hand` (if any) and auto-releases unheld `OneShot` modifiers.
    pub fn release_key_for_hand(
        &mut self,
        hand: Hand,
        layout_kind: KeyboardLayoutKind,
        out: &mut CommandBuffer,
    ) {
        self.release_key_for_hand_inner(hand, layout_kind, None, out);
    }

    /// Releases the key held by `hand` using `layout` metadata to preserve OS lock indicators.
    pub fn release_key_for_hand_in_layout(
        &mut self,
        hand: Hand,
        layout: KeyboardLayout,
        out: &mut CommandBuffer,
    ) {
        self.release_key_for_hand_inner(hand, layout.kind, Some(layout), out);
    }

    fn release_key_for_hand_inner(
        &mut self,
        hand: Hand,
        layout_kind: KeyboardLayoutKind,
        layout: Option<KeyboardLayout>,
        out: &mut CommandBuffer,
    ) {
        self.clear_repeat_for_hand(hand);
        let Some(pk) = self.pressed_keys[hand_idx(hand)].take() else {
            return;
        };
        let visual_for = |state: &Self, idx: u8| match layout {
            Some(l) => state.key_visual_state_in_layout(l, idx),
            None => state.key_visual_state(idx),
        };
        match pk.kind {
            KeyKind::Modifier(mod_key) => {
                let other_holds = self.pressed_keys[hand_idx(hand.other())]
                    .is_some_and(|pk| pk.kind == KeyKind::Modifier(mod_key));
                if let Some(rel_idx) = self.finish_modifier_hold(hand, mod_key, other_holds, out)
                    && rel_idx != pk.key_idx
                {
                    emit_redraw(rel_idx, visual_for(self, rel_idx), out);
                }
                emit_redraw(pk.key_idx, visual_for(self, pk.key_idx), out);
            }
            KeyKind::ImeToggle if layout_kind == KeyboardLayoutKind::Us => {
                emit_redraw(pk.key_idx, visual_for(self, pk.key_idx), out);
                self.release_oneshot_modifiers(out);
            }
            KeyKind::ShortcutCopy | KeyKind::ShortcutPaste => {
                emit_redraw(pk.key_idx, visual_for(self, pk.key_idx), out);
                self.release_oneshot_modifiers(out);
            }
            KeyKind::CloseKeyboard => {}
            KeyKind::Normal | KeyKind::Lock(_) | KeyKind::ImeToggle => {
                if !self.is_held_scancode_on_other_hand(hand, pk.scancode, pk.extended, layout_kind)
                {
                    emit_key(pk.scancode, pk.extended, false, out);
                }
                emit_redraw(pk.key_idx, visual_for(self, pk.key_idx), out);
                self.release_oneshot_modifiers(out);
            }
        }
    }
}
