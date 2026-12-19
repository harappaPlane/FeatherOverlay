use glam::Vec2;

use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyDef, KeyKind, KeyboardLayout, ModKey};
use crate::types::{KeyVisualState, KeyboardLayoutKind};

const ALT_SCANCODE: u16 = 0x38;
const HANKAKU_SCANCODE: u16 = 0x29;

/// Sticky state of a keyboard modifier key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StickyState {
    #[default]
    Off,
    OneShot,
    Locked,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModifierSlot {
    pub state: StickyState,
    pub active: Option<(u8, u16, bool)>,
}

/// VR keyboard hover, active key, and Sticky modifier state machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyboardState {
    pub hovered_key: Option<u8>,
    pub pressed_key: Option<(u8, u16, bool, KeyKind)>,
    pub shift: ModifierSlot,
    pub ctrl: ModifierSlot,
    pub alt: ModifierSlot,
}

fn emit_key(scancode: u16, extended: bool, pressed: bool, out: &mut CommandBuffer) {
    out.push(AppCommand::KeyScanCode {
        scancode,
        extended,
        pressed,
    });
}

fn emit_redraw(key_idx: u8, state: KeyVisualState, out: &mut CommandBuffer) {
    out.push(AppCommand::RedrawKeyboardKey { key_idx, state });
}

impl KeyboardState {
    /// Returns the visual state of `key_idx` for differential keycap rendering.
    #[must_use]
    pub fn key_visual_state(&self, key_idx: u8) -> KeyVisualState {
        if let Some((idx, _, _, kind)) = self.pressed_key
            && idx == key_idx
            && !matches!(kind, KeyKind::Modifier(_))
        {
            return KeyVisualState::Pressed;
        }
        for slot in [self.shift, self.ctrl, self.alt] {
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

    /// Updates hovered keycap highlight when pointing at the keyboard overlay.
    pub fn update_hover(
        &mut self,
        layout: KeyboardLayout,
        uv: Option<Vec2>,
        out: &mut CommandBuffer,
    ) {
        let next = uv.and_then(|p| layout.hit_test(p)).map(|(idx, _)| idx);
        if next == self.hovered_key {
            return;
        }
        let prev = self.hovered_key;
        self.hovered_key = next;
        if let Some(idx) = prev {
            emit_redraw(idx, self.key_visual_state(idx), out);
        }
        if let Some(idx) = next {
            emit_redraw(idx, self.key_visual_state(idx), out);
        }
    }

    /// Handles trigger press on a keycap (`Normal`, `Modifier`, or `ImeToggle`).
    pub fn press_key(
        &mut self,
        key: &KeyDef,
        layout_kind: KeyboardLayoutKind,
        out: &mut CommandBuffer,
    ) {
        match key.kind {
            KeyKind::Modifier(mod_key) => {
                self.toggle_modifier(mod_key, key, out);
                self.pressed_key = Some((key.id, key.scancode, key.extended, key.kind));
            }
            KeyKind::ImeToggle if layout_kind == KeyboardLayoutKind::Us => {
                let wrap_alt = self.alt.state == StickyState::Off;
                if wrap_alt {
                    emit_key(ALT_SCANCODE, false, true, out);
                }
                emit_key(HANKAKU_SCANCODE, false, true, out);
                emit_key(HANKAKU_SCANCODE, false, false, out);
                if wrap_alt {
                    emit_key(ALT_SCANCODE, false, false, out);
                }
                self.pressed_key = Some((key.id, key.scancode, key.extended, key.kind));
                emit_redraw(key.id, KeyVisualState::Pressed, out);
            }
            KeyKind::Normal | KeyKind::ImeToggle => {
                emit_key(key.scancode, key.extended, true, out);
                self.pressed_key = Some((key.id, key.scancode, key.extended, key.kind));
                emit_redraw(key.id, KeyVisualState::Pressed, out);
            }
        }
    }

    /// Releases an active pressed key (if any) and auto-releases `OneShot` modifiers.
    pub fn release_active_key(&mut self, layout_kind: KeyboardLayoutKind, out: &mut CommandBuffer) {
        let Some((idx, scancode, extended, kind)) = self.pressed_key.take() else {
            return;
        };
        match kind {
            KeyKind::Modifier(_) => emit_redraw(idx, self.key_visual_state(idx), out),
            KeyKind::ImeToggle if layout_kind == KeyboardLayoutKind::Us => {
                emit_redraw(idx, self.key_visual_state(idx), out);
                self.release_oneshot_modifiers(out);
            }
            KeyKind::Normal | KeyKind::ImeToggle => {
                emit_key(scancode, extended, false, out);
                emit_redraw(idx, self.key_visual_state(idx), out);
                self.release_oneshot_modifiers(out);
            }
        }
    }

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
        let prev_hovered = self.hovered_key.take();
        let mut redrawn = [None::<u8>; 4];
        let mut count = 0usize;
        for slot in [&mut self.shift, &mut self.ctrl, &mut self.alt] {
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
            if matches!(kind, KeyKind::Normal)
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
    }

    fn toggle_modifier(&mut self, mod_key: ModKey, key: &KeyDef, out: &mut CommandBuffer) {
        let slot = match mod_key {
            ModKey::Shift => &mut self.shift,
            ModKey::Ctrl => &mut self.ctrl,
            ModKey::Alt => &mut self.alt,
        };
        match slot.state {
            StickyState::Off => {
                slot.state = StickyState::OneShot;
                slot.active = Some((key.id, key.scancode, key.extended));
                emit_key(key.scancode, key.extended, true, out);
                emit_redraw(key.id, KeyVisualState::OneShot, out);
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
    }

    fn release_oneshot_modifiers(&mut self, out: &mut CommandBuffer) {
        for slot in [&mut self.shift, &mut self.ctrl, &mut self.alt] {
            if slot.state == StickyState::OneShot {
                slot.state = StickyState::Off;
                if let Some((idx, sc, ext)) = slot.active.take() {
                    emit_key(sc, ext, false, out);
                    emit_redraw(idx, KeyVisualState::Normal, out);
                }
            }
        }
    }
}
