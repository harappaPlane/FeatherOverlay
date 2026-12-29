use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyDef, KeyKind, ModKey};
use crate::types::{KeyVisualState, KeyboardLayoutKind};

use super::keyboard::{KeyboardState, StickyState, emit_key, emit_redraw};

impl KeyboardState {
    /// Releases all held keys and all Sticky modifiers (called on hide/quit/reset).
    pub fn release_all(&mut self, layout_kind: KeyboardLayoutKind, out: &mut CommandBuffer) {
        self.release_all_inner(layout_kind, true, out);
    }

    /// Releases all held keys and Sticky modifiers without emitting keycap redraws.
    pub fn release_all_silent(&mut self, layout_kind: KeyboardLayoutKind, out: &mut CommandBuffer) {
        self.release_all_inner(layout_kind, false, out);
    }

    fn release_all_inner(
        &mut self,
        layout_kind: KeyboardLayoutKind,
        redraw: bool,
        out: &mut CommandBuffer,
    ) {
        let was_shift = self.is_shift_active();
        let prev_hovered = self.hovered_key.take();
        let mut redrawn = [None::<u8>; 5];
        let mut count = 0usize;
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
                if redraw {
                    emit_redraw(idx, KeyVisualState::Normal, out);
                    redrawn[count] = Some(idx);
                    count += 1;
                }
            }
            slot.state = StickyState::Off;
            slot.active = None;
        }
        if let Some((idx, sc, ext, kind)) = self.pressed_key.take() {
            if matches!(kind, KeyKind::Normal | KeyKind::Lock(_))
                || (matches!(kind, KeyKind::ImeToggle) && layout_kind == KeyboardLayoutKind::Jis)
            {
                emit_key(sc, ext, false, out);
            }
            if redraw && !redrawn[..count].contains(&Some(idx)) {
                emit_redraw(idx, KeyVisualState::Normal, out);
                redrawn[count] = Some(idx);
                count += 1;
            }
        }
        if redraw
            && let Some(prev) = prev_hovered
            && !redrawn[..count].contains(&Some(prev))
        {
            emit_redraw(prev, KeyVisualState::Normal, out);
        }
        if redraw && was_shift {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }

    pub(super) fn toggle_modifier(
        &mut self,
        mod_key: ModKey,
        key: &KeyDef,
        out: &mut CommandBuffer,
    ) {
        let was_shift = self.is_shift_active();
        let slot = match mod_key {
            ModKey::Shift => &mut self.shift,
            ModKey::Ctrl => &mut self.ctrl,
            ModKey::Alt => &mut self.alt,
            ModKey::Win => &mut self.win,
        };
        match slot.state {
            StickyState::Off => {
                slot.state = StickyState::OneShot;
                slot.active = Some((key.id, key.scancode, key.extended));
                emit_key(key.scancode, key.extended, true, out);
                emit_redraw(key.id, KeyVisualState::OneShot, out);
            }
            StickyState::OneShot if mod_key == ModKey::Win => {
                let (rel_idx, sc, ext) =
                    slot.active
                        .take()
                        .unwrap_or((key.id, key.scancode, key.extended));
                slot.state = StickyState::Off;
                emit_key(sc, ext, false, out);
                emit_redraw(rel_idx, KeyVisualState::Normal, out);
            }
            StickyState::OneShot => {
                slot.state = StickyState::Locked;
                if let Some((prev_idx, _, _)) = slot.active {
                    emit_redraw(prev_idx, KeyVisualState::Locked, out);
                }
            }
            StickyState::Locked => {
                let (rel_idx, sc, ext) =
                    slot.active
                        .take()
                        .unwrap_or((key.id, key.scancode, key.extended));
                slot.state = StickyState::Off;
                emit_key(sc, ext, false, out);
                emit_redraw(rel_idx, KeyVisualState::Normal, out);
            }
        }
        if was_shift != self.is_shift_active() {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }

    pub(super) fn release_oneshot_modifiers(&mut self, out: &mut CommandBuffer) {
        let was_shift = self.is_shift_active();
        for slot in [
            &mut self.shift,
            &mut self.ctrl,
            &mut self.alt,
            &mut self.win,
        ] {
            if slot.state == StickyState::OneShot {
                slot.state = StickyState::Off;
                if let Some((idx, sc, ext)) = slot.active.take() {
                    emit_key(sc, ext, false, out);
                    emit_redraw(idx, KeyVisualState::Normal, out);
                }
            }
        }
        if was_shift != self.is_shift_active() {
            out.push(AppCommand::RedrawKeyboardFull);
        }
    }
}
