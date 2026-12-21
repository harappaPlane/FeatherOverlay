use arrayvec::ArrayString;
use serde::{Deserialize, Serialize};

use crate::theme::DEFAULT_THEME_NAME;

/// Fixed-capacity theme name stored inline so `AppConfig` stays `Copy`.
pub type ThemeName = ArrayString<64>;

/// Returns the default theme name (`"charcoal"`).
#[must_use]
pub fn default_theme_name() -> ThemeName {
    ThemeName::from(DEFAULT_THEME_NAME).unwrap_or_default()
}

/// UI theme, transparency, and control visibility configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: ThemeName,
    pub reduce_transparency: bool,
    pub panel_opacity: f32,
    pub border_strength: f32,
    pub show_opacity_button: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: default_theme_name(),
            reduce_transparency: false,
            panel_opacity: 1.0,
            border_strength: 1.0,
            show_opacity_button: true,
        }
    }
}
