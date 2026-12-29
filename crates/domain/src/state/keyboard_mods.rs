use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyDef, ModKey};
use crate::types::{Hand, KeyVisualState};

use super::keyboard::{KeyboardState, ModifierSlot, StickyState, emit_key, emit_redraw};

impl KeyboardState {
    /// Marks modifiers held from `Off` (chord-eligible) as chord-used so they release on trigger-up.
    pub fn mark_held_modifiers_chord_used(&mut self) {
        for slot in [
            &mut self.shift,
            &mut self.ctrl,
            &mut self.alt,
            &mut self.win,
        ] {
            if slot.state == StickyState::OneShot && slot.held_by.is_some() && slot.chord_eligible {
                slot.chord_used = true;
            }
        }
    }

    fn mod_slot_mut(&mut self, mod_key: ModKey) -> &mut ModifierSlot {
        match mod_key {
            ModKey::Shift => &mut self.shift,
            ModKey::Ctrl => &mut self.ctrl,
            ModKey::Alt => &mut self.alt,
            ModKey::Win => &mut self.win,
        }
    }

    fn reset_slot_hold(slot: &mut ModifierSlot) {
        slot.held_by = None;
        slot.chord_eligible = false;
        slot.chord_used = false;
    }

    pub(super) fn toggle_modifier_for_hand(
        &mut self,
        hand: Hand,
        mod_key: ModKey,
        key: &KeyDef,
        out: &mut CommandBuffer,
    ) {
        let was_shift = self.is_shift_active();
        let slot = self.mod_slot_mut(mod_key);
        if slot.held_by.is_some_and(|h| h != hand) {
            // Do not advance the Sticky cycle or emit duplicate KEYDOWN while the other hand holds it.
            return;
        }
        match slot.state {
            StickyState::Off => {
                *slot = ModifierSlot {
                    state: StickyState::OneShot,
                    active: Some((key.id, key.scancode, key.extended)),
                    held_by: Some(hand),
                    chord_eligible: true,
                    chord_used: false,
                };
                emit_key(key.scancode, key.extended, true, out);
                emit_redraw(key.id, KeyVisualState::OneShot, out);
            }
            StickyState::OneShot if mod_key != ModKey::Win => {
                slot.state = StickyState::Locked;
                Self::reset_slot_hold(slot);
                if let Some((prev_idx, _, _)) = slot.active {
                    emit_redraw(prev_idx, KeyVisualState::Locked, out);
                }
            }
            StickyState::OneShot | StickyState::Locked => {
                let (rel_idx, sc, ext) =
                    slot.active
                        .take()
                        .unwrap_or((key.id, key.scancode, key.extended));
                *slot = ModifierSlot::default();
                emit_key(sc, ext, false, out);
                emit_redraw(rel_idx, KeyVisualState::Normal, out);
            }
        }
        if was_shift != self.is_shift_active() {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }

    pub(super) fn finish_modifier_hold(
        &mut self,
        hand: Hand,
        mod_key: ModKey,
        other_holds: bool,
        out: &mut CommandBuffer,
    ) -> Option<u8> {
        let was_shift = self.is_shift_active();
        let slot = self.mod_slot_mut(mod_key);
        if slot.held_by != Some(hand) {
            return None;
        }
        if other_holds {
            slot.held_by = Some(hand.other());
            return None;
        }
        let was_chord_used = slot.chord_used;
        Self::reset_slot_hold(slot);
        let mut released_idx = None;
        if was_chord_used && slot.state == StickyState::OneShot {
            slot.state = StickyState::Off;
            if let Some((idx, sc, ext)) = slot.active.take() {
                emit_key(sc, ext, false, out);
                released_idx = Some(idx);
            }
        }
        if was_shift != self.is_shift_active() {
            out.push(AppCommand::RedrawKeyboardFull);
        }
        released_idx
    }

    pub(super) fn release_oneshot_modifiers(&mut self, out: &mut CommandBuffer) {
        let was_shift = self.is_shift_active();
        let mut released = [None::<u8>; 4];
        let mut count = 0usize;
        for slot in [
            &mut self.shift,
            &mut self.ctrl,
            &mut self.alt,
            &mut self.win,
        ] {
            if slot.state == StickyState::OneShot && slot.held_by.is_none() {
                slot.state = StickyState::Off;
                Self::reset_slot_hold(slot);
                if let Some((idx, sc, ext)) = slot.active.take() {
                    emit_key(sc, ext, false, out);
                    released[count] = Some(idx);
                    count += 1;
                }
            }
        }
        for idx in released[..count].iter().flatten().copied() {
            emit_redraw(idx, self.key_visual_state(idx), out);
        }
        if was_shift != self.is_shift_active() {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }
}
