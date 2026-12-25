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

/// UI display language (`"ja"` or `"en"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ja,
    En,
}

impl Language {
    /// Toggles between Japanese and English.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Ja => Self::En,
            Self::En => Self::Ja,
        }
    }

    /// Returns the BCP-47 language code (`"ja"` or `"en"`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }
}

/// UI theme, language, and transparency configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: ThemeName,
    pub language: Language,
    pub reduce_transparency: bool,
    pub panel_opacity: f32,
    pub border_strength: f32,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: default_theme_name(),
            language: Language::default(),
            reduce_transparency: false,
            panel_opacity: 1.0,
            border_strength: 1.0,
        }
    }
}
