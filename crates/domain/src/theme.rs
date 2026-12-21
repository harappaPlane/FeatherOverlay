//! Theme color tokens, built-in definitions, hex parsing, and palette resolution.

mod color;
mod palette;
mod spec;

pub use color::Rgba8;
pub use palette::{ThemePalette, resolve_palette};
pub use spec::{
    BUILTIN_CHARCOAL, BUILTIN_MIDNIGHT, BUILTIN_PAPER, BUILTIN_STONE, DEFAULT_THEME_NAME,
    ThemeSpec, builtin_theme_spec,
};
