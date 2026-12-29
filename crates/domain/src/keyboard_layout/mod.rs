mod builder;
pub mod jis_compact;
pub mod jis_full;
pub mod jis_min;
pub mod us_compact;
pub mod us_full;
pub mod us_min;

use glam::Vec2;

use self::builder::{make_close_key, make_key};
use crate::types::{KeyboardLayoutKind, KeyboardSize};

/// Sticky modifier key identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModKey {
    Shift,
    Ctrl,
    Alt,
    Win,
}

/// OS toggle lock key identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockKey {
    CapsLock,
    NumLock,
    ScrollLock,
}

/// Functional category of a key on the VR keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyKind {
    Normal,
    Modifier(ModKey),
    ImeToggle,
    Lock(LockKey),
    ShortcutCopy,
    ShortcutPaste,
    CloseKeyboard,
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

/// Height in pixels reserved for the keyboard header row (close button).
pub const KEYBOARD_HEADER_HEIGHT_PX: f32 = 40.0;

/// Default keyboard aspect ratio (`Compact` preset: `1184 / 424`).
pub const KEYBOARD_ASPECT_RATIO: f32 = 1184.0 / 424.0;

/// Static preset metadata and key table for a `(KeyboardLayoutKind, KeyboardSize)` pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutSpec {
    pub kind: KeyboardLayoutKind,
    pub size: KeyboardSize,
    pub width_px: u32,
    pub height_px: u32,
    pub width_scale: f32,
    pub keys: &'static [KeyDef],
}

impl LayoutSpec {
    /// Returns the static layout specification for `(kind, size)`.
    #[must_use]
    pub const fn for_preset(kind: KeyboardLayoutKind, size: KeyboardSize) -> Self {
        let (width_px, height_px, width_scale) = match size {
            KeyboardSize::Minimum => (1120, 424, 0.95),
            KeyboardSize::Compact => (1184, 424, 1.00),
            KeyboardSize::FullSize => (1464, 424, 1.24),
        };
        let keys = match (kind, size) {
            (KeyboardLayoutKind::Jis, KeyboardSize::Minimum) => jis_min::KEYS,
            (KeyboardLayoutKind::Jis, KeyboardSize::Compact) => jis_compact::KEYS,
            (KeyboardLayoutKind::Jis, KeyboardSize::FullSize) => jis_full::KEYS,
            (KeyboardLayoutKind::Us, KeyboardSize::Minimum) => us_min::KEYS,
            (KeyboardLayoutKind::Us, KeyboardSize::Compact) => us_compact::KEYS,
            (KeyboardLayoutKind::Us, KeyboardSize::FullSize) => us_full::KEYS,
        };
        Self {
            kind,
            size,
            width_px,
            height_px,
            width_scale,
            keys,
        }
    }

    /// Returns texture aspect ratio (`width_px / height_px`).
    #[must_use]
    pub const fn aspect_ratio(&self) -> f32 {
        (self.width_px as f32) / (self.height_px as f32)
    }

    /// Computes physical overlay width in meters scaled by this preset's `width_scale`.
    #[must_use]
    pub fn effective_width_meters(&self, base_width_meters: f32) -> f32 {
        let base = if base_width_meters.is_finite() && base_width_meters > 0.0 {
            base_width_meters
        } else {
            0.8
        };
        base * self.width_scale
    }

    /// Returns texture dimensions `(width_px, height_px)`.
    #[must_use]
    pub const fn dimensions(&self) -> (u32, u32) {
        (self.width_px, self.height_px)
    }
}

/// Selected VR keyboard layout with static key table lookup and UV hit-testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardLayout {
    pub kind: KeyboardLayoutKind,
    pub size: KeyboardSize,
    pub keys: &'static [KeyDef],
}

impl KeyboardLayout {
    /// Returns the static layout for `(kind, size)`.
    #[must_use]
    pub const fn for_preset(kind: KeyboardLayoutKind, size: KeyboardSize) -> Self {
        let spec = LayoutSpec::for_preset(kind, size);
        Self {
            kind: spec.kind,
            size: spec.size,
            keys: spec.keys,
        }
    }

    /// Returns the static layout for `kind` using the default `Compact` size.
    #[must_use]
    pub const fn for_kind(kind: KeyboardLayoutKind) -> Self {
        Self::for_preset(kind, KeyboardSize::Compact)
    }

    /// Returns the full [`LayoutSpec`] for this layout.
    #[must_use]
    pub const fn spec(&self) -> LayoutSpec {
        LayoutSpec::for_preset(self.kind, self.size)
    }

    /// Returns this layout's texture aspect ratio (`width_px / height_px`).
    #[must_use]
    pub const fn aspect_ratio(&self) -> f32 {
        self.spec().aspect_ratio()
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
