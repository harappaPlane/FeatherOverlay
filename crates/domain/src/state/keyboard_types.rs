use crate::commands::{AppCommand, CommandBuffer};
use crate::keyboard_layout::KeyKind;
use crate::types::{Hand, KeyVisualState};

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
    pub held_by: Option<Hand>,
    pub chord_eligible: bool,
    pub chord_used: bool,
}

/// Active key currently held down by one controller hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressedKey {
    pub key_idx: u8,
    pub scancode: u16,
    pub extended: bool,
    pub kind: KeyKind,
}

/// Active key-repeat scheduling state for the most recently pressed normal key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRepeatState {
    pub hand: Hand,
    pub key_idx: u8,
    pub scancode: u16,
    pub extended: bool,
    pub next_repeat_ms: u64,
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
