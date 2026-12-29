use std::io;
use std::path::Path;
use std::time::SystemTime;

use domain::AppConfig;
use serde::Deserialize;

use super::io::{ConfigLoadError, atomic_write_text, read_text_with_retry};

/// Thin serde view over the `[notifications]` table to read `blocked_apps`
/// without changing `domain::AppConfig`, which must stay `Copy`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct NotificationsFileSection {
    blocked_apps: Vec<String>,
}

/// Thin top-level serde wrapper for app-only configuration fields.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ConfigFile {
    notifications: NotificationsFileSection,
}

/// Reads, parses, and validates `config.toml` plus `[notifications].blocked_apps`.
pub fn load_config_with_blocked(path: &Path) -> Result<(AppConfig, Vec<String>), ConfigLoadError> {
    let content = read_text_with_retry(path).map_err(ConfigLoadError::Io)?;
    let parsed: AppConfig = toml::from_str(&content).map_err(ConfigLoadError::Parse)?;
    parsed.validate().map_err(ConfigLoadError::Validation)?;
    let wrapper: ConfigFile = toml::from_str(&content).map_err(ConfigLoadError::Parse)?;
    Ok((parsed, wrapper.notifications.blocked_apps))
}

/// Atomically writes `cfg` plus `blocked_apps` merged into the `[notifications]`
/// table so a write-back never erases the user's blocklist.
pub fn atomic_write_config_with_blocked(
    path: &Path,
    cfg: &AppConfig,
    blocked_apps: &[String],
) -> io::Result<Option<SystemTime>> {
    let rendered = toml::to_string_pretty(cfg)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let mut table: toml::Table = rendered
        .parse()
        .map_err(|err: toml::de::Error| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let section = table
        .entry("notifications".to_owned())
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let toml::Value::Table(notifications) = section else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "config notifications section is not a table",
        ));
    };
    let items: Vec<toml::Value> = blocked_apps
        .iter()
        .map(|app| toml::Value::String(app.clone()))
        .collect();
    notifications.insert("blocked_apps".to_owned(), toml::Value::Array(items));
    let serialized = toml::to_string_pretty(&table)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    atomic_write_text(path, &serialized)
}
