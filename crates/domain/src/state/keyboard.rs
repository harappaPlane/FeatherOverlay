use glam::Vec2;

use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::{KeyDef, KeyKind, KeyboardLayout};
use crate::types::{KeyVisualState, KeyboardLayoutKind, KeyboardLockStates};

const ALT_SCANCODE: u16 = 0x38;
const HANKAKU_SCANCODE: u16 = 0x29;
const L_CTRL_SCANCODE: u16 = 0x1D;
const C_SCANCODE: u16 = 0x2E;
const V_SCANCODE: u16 = 0x2F;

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
    pub win: ModifierSlot,
    pub os_locks: KeyboardLockStates,
}

pub(super) fn emit_key(scancode: u16, extended: bool, pressed: bool, out: &mut CommandBuffer) {
    out.push(AppCommand::KeyScanCode {
        scancode,
        extended,
        pressed,
    });
}

pub(super) fn emit_redraw(key_idx: u8, state: KeyVisualState, out: &mut CommandBuffer) {
    out.push(AppCommand::RedrawKeyboardKey { key_idx, state });
}

impl KeyboardState {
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
            let state = self.key_visual_state_in_layout(layout, idx);
            emit_redraw(idx, state, out);
        }
        if let Some(idx) = next {
            let state = self.key_visual_state_in_layout(layout, idx);
            emit_redraw(idx, state, out);
        }
    }

    /// Handles trigger press on a keycap.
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
            KeyKind::ShortcutCopy | KeyKind::ShortcutPaste => {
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
                self.pressed_key = Some((key.id, key.scancode, key.extended, key.kind));
                emit_redraw(key.id, KeyVisualState::Pressed, out);
            }
            KeyKind::CloseKeyboard => {}
            KeyKind::Normal | KeyKind::Lock(_) | KeyKind::ImeToggle => {
                emit_key(key.scancode, key.extended, true, out);
                self.pressed_key = Some((key.id, key.scancode, key.extended, key.kind));
                emit_redraw(key.id, KeyVisualState::Pressed, out);
            }
        }
    }

    /// Releases an active pressed key (if any) and auto-releases `OneShot` modifiers.
    pub fn release_active_key(&mut self, layout: KeyboardLayout, out: &mut CommandBuffer) {
        let Some((idx, scancode, extended, kind)) = self.pressed_key.take() else {
            return;
        };
        match kind {
            KeyKind::Modifier(_) => {
                let state = self.key_visual_state_in_layout(layout, idx);
                emit_redraw(idx, state, out);
            }
            KeyKind::ImeToggle if layout.kind == KeyboardLayoutKind::Us => {
                let state = self.key_visual_state_in_layout(layout, idx);
                emit_redraw(idx, state, out);
                self.release_oneshot_modifiers(out);
            }
            KeyKind::ShortcutCopy | KeyKind::ShortcutPaste => {
                let state = self.key_visual_state_in_layout(layout, idx);
                emit_redraw(idx, state, out);
                self.release_oneshot_modifiers(out);
            }
            KeyKind::CloseKeyboard => {}
            KeyKind::Normal | KeyKind::Lock(_) | KeyKind::ImeToggle => {
                emit_key(scancode, extended, false, out);
                let state = self.key_visual_state_in_layout(layout, idx);
                emit_redraw(idx, state, out);
                self.release_oneshot_modifiers(out);
            }
        }
    }
}
