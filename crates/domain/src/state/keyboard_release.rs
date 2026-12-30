use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::KeyKind;
use crate::types::{Hand, KeyVisualState, KeyboardLayoutKind};

use super::keyboard::{KeyboardState, ModifierSlot, StickyState, emit_key, emit_redraw};

impl KeyboardState {
    /// Releases all held keys on both hands and all Sticky modifiers (called on hide/quit/reset).
    pub fn release_all(&mut self, layout_kind: KeyboardLayoutKind, out: &mut CommandBuffer) {
        self.release_all_inner(layout_kind, true, out);
    }

    /// Releases all held keys on both hands and Sticky modifiers without emitting keycap redraws.
    pub fn release_all_silent(&mut self, layout_kind: KeyboardLayoutKind, out: &mut CommandBuffer) {
        self.release_all_inner(layout_kind, false, out);
    }

    /// Releases all keys physically held by either hand and clears hover on both hands.
    ///
    /// Any `OneShot` modifier held by a trigger at entry is always released to `Off` (`KEYUP`)
    /// symmetrically regardless of hand order or `chord_used`; unheld Sticky modifiers remain.
    pub fn release_held_keys_and_hover(
        &mut self,
        layout_kind: KeyboardLayoutKind,
        out: &mut CommandBuffer,
    ) {
        self.clear_repeat();
        let was_shift = self.is_shift_active();
        let held_oneshot = [
            self.shift.state == StickyState::OneShot && self.shift.held_by.is_some(),
            self.ctrl.state == StickyState::OneShot && self.ctrl.held_by.is_some(),
            self.alt.state == StickyState::OneShot && self.alt.held_by.is_some(),
            self.win.state == StickyState::OneShot && self.win.held_by.is_some(),
        ];
        self.release_key_for_hand(Hand::Left, layout_kind, out);
        self.release_key_for_hand(Hand::Right, layout_kind, out);
        let mut released = [None::<u8>; 4];
        let mut count = 0usize;
        for (i, slot) in [
            &mut self.shift,
            &mut self.ctrl,
            &mut self.alt,
            &mut self.win,
        ]
        .into_iter()
        .enumerate()
        {
            if held_oneshot[i] && slot.state == StickyState::OneShot {
                if let Some((idx, sc, ext)) = slot.active.take() {
                    emit_key(sc, ext, false, out);
                    released[count] = Some(idx);
                    count += 1;
                }
                *slot = ModifierSlot::default();
            }
        }
        for idx in released[..count].iter().flatten().copied() {
            emit_redraw(idx, self.key_visual_state(idx), out);
        }
        for hi in 0..2 {
            if let Some(prev) = self.hovered_keys[hi].take() {
                emit_redraw(prev, self.key_visual_state(prev), out);
            }
        }
        if was_shift != self.is_shift_active() {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }

    fn release_all_inner(
        &mut self,
        layout_kind: KeyboardLayoutKind,
        redraw: bool,
        out: &mut CommandBuffer,
    ) {
        self.clear_repeat();
        let was_shift = self.is_shift_active();
        let prev_hovered = [self.hovered_keys[0].take(), self.hovered_keys[1].take()];
        let mut redrawn = [None::<u8>; 8];
        let mut count = 0usize;
        let mut push_redraw = |idx: u8, out: &mut CommandBuffer| {
            if redraw && !redrawn[..count].contains(&Some(idx)) {
                emit_redraw(idx, KeyVisualState::Normal, out);
                redrawn[count] = Some(idx);
                count += 1;
            }
        };
        for slot in [
            &mut self.shift,
            &mut self.ctrl,
            &mut self.alt,
            &mut self.win,
        ] {
            if slot.state != StickyState::Off
                && let Some((idx, sc, ext)) = slot.active.take()
            {
                emit_key(sc, ext, false, out);
                push_redraw(idx, out);
            }
            *slot = ModifierSlot::default();
        }
        let mut released_sc = [None::<(u16, bool)>; 2];
        let mut released_sc_count = 0usize;
        for slot in &mut self.pressed_keys {
            if let Some(pk) = slot.take() {
                let is_held_sc = matches!(pk.kind, KeyKind::Normal | KeyKind::Lock(_))
                    || (matches!(pk.kind, KeyKind::ImeToggle)
                        && layout_kind == KeyboardLayoutKind::Jis);
                if is_held_sc {
                    let pair = (pk.scancode, pk.extended);
                    if !released_sc[..released_sc_count].contains(&Some(pair)) {
                        emit_key(pk.scancode, pk.extended, false, out);
                        released_sc[released_sc_count] = Some(pair);
                        released_sc_count += 1;
                    }
                }
                push_redraw(pk.key_idx, out);
            }
        }
        for prev in prev_hovered.into_iter().flatten() {
            push_redraw(prev, out);
        }
        if redraw && was_shift {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }
}
