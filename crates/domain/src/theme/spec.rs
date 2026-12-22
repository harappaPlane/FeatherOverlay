use super::Rgba8;

/// Name of the built-in default theme.
pub const DEFAULT_THEME_NAME: &str = "charcoal";

/// Theme definition loaded from `themes.toml` (required + optional tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeSpec {
    pub panel_bg: Rgba8,
    pub surface: Rgba8,
    pub surface_muted: Rgba8,
    pub border: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub accent: Rgba8,
    pub accent_text: Rgba8,
    pub warning: Rgba8,
    pub danger: Rgba8,
    pub surface_hover: Option<Rgba8>,
    pub surface_pressed: Option<Rgba8>,
    pub border_hover: Option<Rgba8>,
    pub laser: Option<Rgba8>,
    pub charging: Option<Rgba8>,
    pub glass_sheen_top: Option<Rgba8>,
    pub glass_sheen_bottom: Option<Rgba8>,
    pub glass_edge_top: Option<Rgba8>,
    pub glass_edge_bottom: Option<Rgba8>,
    pub text_shadow: Option<Rgba8>,
}

const fn rgba(hex: u32) -> Rgba8 {
    Rgba8([
        (hex >> 24) as u8,
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
    ])
}

const fn builtin_spec(colors: [u32; 10]) -> ThemeSpec {
    ThemeSpec {
        panel_bg: rgba(colors[0]),
        surface: rgba(colors[1]),
        surface_muted: rgba(colors[2]),
        border: rgba(colors[3]),
        text_primary: rgba(colors[4]),
        text_secondary: rgba(colors[5]),
        accent: rgba(colors[6]),
        accent_text: rgba(colors[7]),
        warning: rgba(colors[8]),
        danger: rgba(colors[9]),
        surface_hover: None,
        surface_pressed: None,
        border_hover: None,
        laser: None,
        charging: None,
        glass_sheen_top: None,
        glass_sheen_bottom: None,
        glass_edge_top: None,
        glass_edge_bottom: None,
        text_shadow: None,
    }
}

/// Built-in dark charcoal theme.
pub const BUILTIN_CHARCOAL: ThemeSpec = builtin_spec([
    0x1016248C, 0xFFFFFF14, 0xFFFFFF0A, 0xFFFFFF14, 0xF4F6FAFF, 0xF4F6FA99, 0x5DCAA5FF, 0x0E141BFF,
    0xEF9F27FF, 0xF09595FF,
]);

/// Built-in light off-white paper theme.
pub const BUILTIN_PAPER: ThemeSpec = builtin_spec([
    0xF2F1ECB8, 0x1A1C2012, 0x1A1C200A, 0x1A1C2022, 0x1C1E22FF, 0x1C1E2299, 0x1D8A6BFF, 0xF7F7F5FF,
    0xB86E00FF, 0xC93B3BFF,
]);

/// Built-in warm greige stone theme.
pub const BUILTIN_STONE: ThemeSpec = builtin_spec([
    0x23201CA6, 0xFAF6F016, 0xFAF6F00C, 0xFAF6F01A, 0xF6F2ECFF, 0xF6F2EC99, 0x8AB89FFF, 0x1C1A17FF,
    0xE3A64BFF, 0xE07A7AFF,
]);

/// Built-in deep navy midnight theme.
pub const BUILTIN_MIDNIGHT: ThemeSpec = builtin_spec([
    0x0B1120B3, 0xDCE8FF14, 0xDCE8FF0A, 0x9BB8FF1F, 0xEFF4FFFF, 0xEFF4FF99, 0x6CA8FFFF, 0x0B1120FF,
    0xF2B34BFF, 0xF28B8BFF,
]);

/// Returns the built-in theme spec for `name`, if defined.
#[must_use]
pub fn builtin_theme_spec(name: &str) -> Option<ThemeSpec> {
    match name {
        "charcoal" => Some(BUILTIN_CHARCOAL),
        "paper" => Some(BUILTIN_PAPER),
        "stone" => Some(BUILTIN_STONE),
        "midnight" => Some(BUILTIN_MIDNIGHT),
        _ => None,
    }
}
