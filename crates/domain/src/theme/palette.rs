use super::Rgba8;
use super::spec::{BUILTIN_CHARCOAL, ThemeSpec, builtin_theme_spec};
use crate::config::UiConfig;
use crate::ui_tokens::REDUCE_TRANSPARENCY_MIN_ALPHA;

/// Fully resolved 20-token palette (`Copy`, 80 bytes) used for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub panel_bg: Rgba8,
    pub surface: Rgba8,
    pub surface_muted: Rgba8,
    pub surface_hover: Rgba8,
    pub surface_pressed: Rgba8,
    pub border: Rgba8,
    pub border_hover: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub accent: Rgba8,
    pub accent_text: Rgba8,
    pub warning: Rgba8,
    pub danger: Rgba8,
    pub laser: Rgba8,
    pub charging: Rgba8,
    pub glass_sheen_top: Rgba8,
    pub glass_sheen_bottom: Rgba8,
    pub glass_edge_top: Rgba8,
    pub glass_edge_bottom: Rgba8,
    pub text_shadow: Rgba8,
}

fn mix_toward(color: Rgba8, target: u8, amount: f32) -> Rgba8 {
    let channel =
        |c: u8| (f32::from(c) * (1.0 - amount) + f32::from(target) * amount).round() as u8;
    Rgba8::new(
        channel(color.r()),
        channel(color.g()),
        channel(color.b()),
        color.a(),
    )
}

fn midpoint(a: Rgba8, b: Rgba8) -> Rgba8 {
    let mut out = [0u8; 4];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = ((u16::from(a.0[i]) + u16::from(b.0[i])) / 2) as u8;
    }
    Rgba8(out)
}

fn scale_alpha(a: u8, scale: f32) -> u8 {
    (f32::from(a) * scale).round().clamp(0.0, 255.0) as u8
}

impl ThemePalette {
    /// Resolves `spec` with automatic token derivation and `[ui]` adjustments.
    #[must_use]
    pub fn resolve(spec: &ThemeSpec, ui: &UiConfig) -> Self {
        let light = spec.panel_bg.is_light();
        let surface_hover = spec.surface_hover.unwrap_or_else(|| {
            if light {
                mix_toward(spec.surface, 0, 0.08)
                    .with_alpha(spec.surface.a().saturating_add(16).max(20))
            } else {
                mix_toward(spec.surface, 255, 0.16)
                    .with_alpha(spec.surface.a().saturating_add(20).max(41))
            }
        });
        let surface_pressed = spec.surface_pressed.unwrap_or_else(|| {
            if light {
                mix_toward(spec.surface, 0, 0.14)
                    .with_alpha(spec.surface.a().saturating_add(28).max(36))
            } else {
                mix_toward(spec.surface, 255, 0.26)
                    .with_alpha(spec.surface.a().saturating_add(46).max(66))
            }
        });
        let border_hover = spec
            .border_hover
            .unwrap_or_else(|| midpoint(spec.border, spec.text_primary));
        let glass_sheen_top = spec
            .glass_sheen_top
            .unwrap_or_else(|| Rgba8::new(255, 255, 255, if light { 0x7A } else { 0x24 }));
        let glass_sheen_bottom = spec.glass_sheen_bottom.unwrap_or_else(|| {
            if light {
                Rgba8::new(0, 0, 0, 0x0D)
            } else {
                Rgba8::new(255, 255, 255, 0x0A)
            }
        });
        let glass_edge_top = spec
            .glass_edge_top
            .unwrap_or_else(|| Rgba8::new(255, 255, 255, if light { 0xCC } else { 0x47 }));
        let glass_edge_bottom = spec.glass_edge_bottom.unwrap_or_else(|| {
            if light {
                Rgba8::new(0, 0, 0, 0x17)
            } else {
                Rgba8::new(255, 255, 255, 0x0D)
            }
        });
        let text_shadow = spec
            .text_shadow
            .unwrap_or_else(|| Rgba8::new(0, 0, 0, if light { 0x00 } else { 0x59 }));

        let opacity = if ui.panel_opacity.is_finite() {
            ui.panel_opacity.clamp(0.3, 1.0)
        } else {
            1.0
        };
        let mut panel_bg = spec
            .panel_bg
            .with_alpha(scale_alpha(spec.panel_bg.a(), opacity));
        let mut glass_sheen_top = glass_sheen_top;
        let mut glass_sheen_bottom = glass_sheen_bottom;
        if ui.reduce_transparency {
            panel_bg = panel_bg.with_alpha(panel_bg.a().max(REDUCE_TRANSPARENCY_MIN_ALPHA));
            glass_sheen_top = glass_sheen_top.with_alpha(glass_sheen_top.a() / 2);
            glass_sheen_bottom = glass_sheen_bottom.with_alpha(glass_sheen_bottom.a() / 2);
        }
        let strength = if ui.border_strength.is_finite() {
            ui.border_strength.clamp(0.0, 2.0)
        } else {
            1.0
        };
        let border = spec
            .border
            .with_alpha(scale_alpha(spec.border.a(), strength));
        let border_hover = border_hover.with_alpha(scale_alpha(border_hover.a(), strength));

        Self {
            panel_bg,
            surface: spec.surface,
            surface_muted: spec.surface_muted,
            surface_hover,
            surface_pressed,
            border,
            border_hover,
            text_primary: spec.text_primary,
            text_secondary: spec.text_secondary,
            accent: spec.accent,
            accent_text: spec.accent_text,
            warning: spec.warning,
            danger: spec.danger,
            laser: spec.laser.unwrap_or(spec.accent),
            charging: spec.charging.unwrap_or(spec.accent),
            glass_sheen_top,
            glass_sheen_bottom,
            glass_edge_top,
            glass_edge_bottom,
            text_shadow,
        }
    }

    /// Resolves a built-in theme by `name` with `[ui]` adjustments.
    #[must_use]
    pub fn builtin(name: &str, ui: &UiConfig) -> Option<Self> {
        builtin_theme_spec(name).map(|spec| Self::resolve(&spec, ui))
    }

    /// Resolves the built-in `charcoal` theme with `[ui]` adjustments.
    #[must_use]
    pub fn default_charcoal(ui: &UiConfig) -> Self {
        Self::resolve(&BUILTIN_CHARCOAL, ui)
    }
}

/// Resolves `spec` with automatic token derivation and `[ui]` adjustments.
#[must_use]
pub fn resolve_palette(spec: &ThemeSpec, ui: &UiConfig) -> ThemePalette {
    ThemePalette::resolve(spec, ui)
}
