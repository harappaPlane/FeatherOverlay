//! `themes.toml` loading, parsing, fallback resolution, and theme catalog management.

mod spec_parser;

use std::fmt;
use std::io;
use std::path::Path;
use std::time::SystemTime;

use domain::{
    BUILTIN_CHARCOAL, DEFAULT_THEME_NAME, ThemePalette, ThemeSpec, UiConfig, builtin_theme_spec,
};

use crate::config_watcher::io::{atomic_write_text, file_mtime, read_text_with_retry};

/// Default theme template written on first launch when `themes.toml` is missing.
const DEFAULT_THEMES_TEMPLATE: &str = include_str!("../../../themes.toml");

/// Errors returned when loading or parsing `themes.toml`.
#[derive(Debug)]
pub enum ThemeLoadError {
    Io(io::Error),
    Parse(toml::de::Error),
    Empty,
}

impl fmt::Display for ThemeLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "themes I/O error: {err}"),
            Self::Parse(err) => write!(f, "themes TOML parse error: {err}"),
            Self::Empty => write!(f, "themes file contains no valid themes"),
        }
    }
}

impl std::error::Error for ThemeLoadError {}

/// Swatch entry `(theme_name, panel_rgb, accent_rgb)` rendered in theme settings.
pub type ThemeSwatchEntry = (String, [u8; 3], [u8; 3]);

/// Ordered catalog of theme definitions loaded from `themes.toml` or built-ins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCatalog {
    entries: Vec<(String, ThemeSpec)>,
}

impl ThemeCatalog {
    /// Returns the catalog containing the four built-in themes in canonical order.
    #[must_use]
    pub fn builtin() -> Self {
        let names = ["charcoal", "paper", "stone", "midnight"];
        let entries = names
            .into_iter()
            .filter_map(|name| builtin_theme_spec(name).map(|spec| (name.to_owned(), spec)))
            .collect();
        Self { entries }
    }

    /// Parses `[themes.<name>]` tables, skipping individual invalid themes.
    pub fn parse_toml(content: &str) -> Result<Self, ThemeLoadError> {
        parse_themes_toml(content)
    }

    /// Loads `path`, writing the default template when missing, with builtin fallback.
    #[must_use]
    pub fn load_or_init(path: &Path) -> (Self, Option<SystemTime>) {
        if !path.exists() {
            let mtime = match atomic_write_text(path, DEFAULT_THEMES_TEMPLATE) {
                Ok(mtime) => mtime,
                Err(err) => {
                    log::warn!(
                        "[theme] initial default themes.toml write failed ({err}); using built-in themes"
                    );
                    return (Self::builtin(), None);
                }
            };
            return match parse_themes_toml(DEFAULT_THEMES_TEMPLATE) {
                Ok(catalog) => (catalog, mtime),
                Err(err) => {
                    log::error!(
                        "[theme] default themes template parse failed ({err}); using built-in themes"
                    );
                    (Self::builtin(), mtime)
                }
            };
        }
        let mtime = file_mtime(path);
        match load_themes_file(path) {
            Ok(catalog) => (catalog, mtime),
            Err(err) => {
                log::warn!("[theme] initial themes load failed ({err}); using built-in themes");
                (Self::builtin(), mtime)
            }
        }
    }

    /// Resolves the palette for `ui.theme`, falling back to `charcoal` and built-ins.
    #[must_use]
    pub fn resolve(&self, ui: &UiConfig) -> ThemePalette {
        self.spec(ui.theme.as_str())
            .or_else(|| self.spec(DEFAULT_THEME_NAME))
            .map_or_else(
                || ThemePalette::default_charcoal(ui),
                |spec| ThemePalette::resolve(spec, ui),
            )
    }

    /// Returns theme names in catalog order.
    #[must_use]
    pub fn theme_names(&self) -> Vec<String> {
        self.entries.iter().map(|(name, _)| name.clone()).collect()
    }

    /// Returns the next theme name in cyclic catalog order.
    #[must_use]
    pub fn next_theme_name<'a>(&'a self, current: &str) -> &'a str {
        if self.entries.is_empty() {
            return DEFAULT_THEME_NAME;
        }
        match self.entries.iter().position(|(name, _)| name == current) {
            Some(index) => self.entries[(index + 1) % self.entries.len()].0.as_str(),
            None => self.entries[0].0.as_str(),
        }
    }

    /// Returns swatch colors `(name, panel_rgb, accent_rgb)` in catalog order.
    #[must_use]
    pub fn theme_swatches(&self) -> Vec<ThemeSwatchEntry> {
        self.entries
            .iter()
            .map(|(name, spec)| {
                (
                    name.clone(),
                    [spec.panel_bg.r(), spec.panel_bg.g(), spec.panel_bg.b()],
                    [spec.accent.r(), spec.accent.g(), spec.accent.b()],
                )
            })
            .collect()
    }

    /// Returns the theme name at catalog `index`, if present.
    #[must_use]
    pub fn theme_name_at(&self, index: usize) -> Option<&str> {
        self.entries.get(index).map(|(name, _)| name.as_str())
    }

    /// Resolves `name`'s spec with default-theme and built-in charcoal fallbacks.
    #[must_use]
    pub fn active_spec(&self, name: &str) -> ThemeSpec {
        self.spec(name)
            .or_else(|| self.spec(DEFAULT_THEME_NAME))
            .copied()
            .unwrap_or(BUILTIN_CHARCOAL)
    }

    fn spec(&self, name: &str) -> Option<&ThemeSpec> {
        self.entries
            .iter()
            .find(|(entry_name, _)| entry_name == name)
            .map(|(_, spec)| spec)
    }
}

/// Parses `themes.toml` content into an ordered [`ThemeCatalog`].
pub fn parse_themes_toml(content: &str) -> Result<ThemeCatalog, ThemeLoadError> {
    let entries = spec_parser::parse_themes(content).map_err(ThemeLoadError::Parse)?;
    if entries.is_empty() {
        return Err(ThemeLoadError::Empty);
    }
    Ok(ThemeCatalog { entries })
}

/// Reads and parses `path` with brief retries for transient file locks.
pub fn load_themes_file(path: &Path) -> Result<ThemeCatalog, ThemeLoadError> {
    let content = read_text_with_retry(path).map_err(ThemeLoadError::Io)?;
    parse_themes_toml(&content)
}
