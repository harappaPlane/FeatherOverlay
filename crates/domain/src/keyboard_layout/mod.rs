pub mod jis;
pub mod us;

use glam::Vec2;

use crate::types::KeyboardLayoutKind;

/// Sticky modifier key identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModKey {
    Shift,
    Ctrl,
    Alt,
    Win,
}

/// Functional category of a key on the VR keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyKind {
    Normal,
    Modifier(ModKey),
    ImeToggle,
}

/// Static key definition using normalized UV bounds `[0, 1]^2` and IBM PC Set 1 scancodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyDef {
    pub id: u8,
    pub label: &'static str,
    pub shift_label: &'static str,
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
    pub scancode: u16,
    pub extended: bool,
    pub kind: KeyKind,
}

/// Aspect ratio (`width / height`) of the `1024 x 384` keyboard texture.
pub const KEYBOARD_ASPECT_RATIO: f32 = 1024.0 / 384.0;

/// Selected VR keyboard layout with static key table lookup and UV hit-testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardLayout {
    pub kind: KeyboardLayoutKind,
    pub keys: &'static [KeyDef],
}

impl KeyboardLayout {
    /// Returns the static layout for `kind`.
    #[must_use]
    pub const fn for_kind(kind: KeyboardLayoutKind) -> Self {
        match kind {
            KeyboardLayoutKind::Jis => Self {
                kind,
                keys: jis::KEYS,
            },
            KeyboardLayoutKind::Us => Self {
                kind,
                keys: us::KEYS,
            },
        }
    }

    /// Returns the static key slice.
    #[must_use]
    pub const fn keys(&self) -> &'static [KeyDef] {
        self.keys
    }

    /// Looks up a key by its `id`.
    #[must_use]
    pub fn key_by_id(&self, id: u8) -> Option<&'static KeyDef> {
        if let Some(k) = self.keys.get(id as usize)
            && k.id == id
        {
            return Some(k);
        }
        self.keys.iter().find(|k| k.id == id)
    }

    /// Hit-tests a normalized UV coordinate `[0, 1]^2` against the key rectangles.
    #[must_use]
    pub fn hit_test(&self, uv: Vec2) -> Option<(u8, &'static KeyDef)> {
        if !uv.x.is_finite()
            || !uv.y.is_finite()
            || !(0.0..=1.0).contains(&uv.x)
            || !(0.0..=1.0).contains(&uv.y)
        {
            return None;
        }
        for k in self.keys {
            if uv.x >= k.u_min && uv.x <= k.u_max && uv.y >= k.v_min && uv.y <= k.v_max {
                return Some((k.id, k));
            }
        }
        None
    }
}
