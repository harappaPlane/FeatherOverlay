use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use domain::{AppConfig, ConfigError};

const READ_RETRY_ATTEMPTS: usize = 3;
const READ_RETRY_DELAY: Duration = Duration::from_millis(15);
const RENAME_RETRY_ATTEMPTS: usize = 5;
const RENAME_RETRY_DELAY: Duration = Duration::from_millis(20);

/// Errors returned when loading or validating `config.toml`.
#[derive(Debug)]
pub enum ConfigLoadError {
    Io(io::Error),
    Parse(toml::de::Error),
    Validation(ConfigError),
}

impl fmt::Display for ConfigLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "config I/O error: {err}"),
            Self::Parse(err) => write!(f, "config TOML parse error: {err}"),
            Self::Validation(err) => write!(f, "config validation error: {err}"),
        }
    }
}

impl std::error::Error for ConfigLoadError {}

/// Reads raw bytes from a file with brief retries for transient file locks.
pub(crate) fn read_bytes_with_retry(path: &Path) -> io::Result<Vec<u8>> {
    let mut last_err = None;
    for attempt in 0..READ_RETRY_ATTEMPTS {
        match fs::read(path) {
            Ok(bytes) => return Ok(bytes),
            Err(err) => {
                last_err = Some(err);
                if attempt + 1 < READ_RETRY_ATTEMPTS {
                    thread::sleep(READ_RETRY_DELAY);
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::other("read retry exhausted")))
}

/// Reads a UTF-8 text file with brief retries for transient file locks.
pub(crate) fn read_text_with_retry(path: &Path) -> io::Result<String> {
    let mut last_err = None;
    for attempt in 0..READ_RETRY_ATTEMPTS {
        match fs::read_to_string(path) {
            Ok(content) => return Ok(content),
            Err(err) => {
                last_err = Some(err);
                if attempt + 1 < READ_RETRY_ATTEMPTS {
                    thread::sleep(READ_RETRY_DELAY);
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::other("read retry exhausted")))
}

/// Reads, parses, and validates `config.toml` with brief retries for transient file locks.
pub fn load_config_file(path: &Path) -> Result<AppConfig, ConfigLoadError> {
    let content = read_text_with_retry(path).map_err(ConfigLoadError::Io)?;
    let parsed: AppConfig = toml::from_str(&content).map_err(ConfigLoadError::Parse)?;
    parsed.validate().map_err(ConfigLoadError::Validation)?;
    Ok(parsed)
}

/// Retries a fallible I/O operation up to `attempts` times (`0` means one attempt),
/// sleeping `delay` between failed attempts.
pub fn retry_io_op<F>(attempts: usize, delay: Duration, mut op: F) -> io::Result<()>
where
    F: FnMut() -> io::Result<()>,
{
    let max_attempts = attempts.max(1);
    let mut attempt = 0;
    loop {
        match op() {
            Ok(()) => return Ok(()),
            Err(err) if attempt + 1 >= max_attempts => return Err(err),
            Err(_) => {
                attempt += 1;
                thread::sleep(delay);
            }
        }
    }
}

/// Reads the file's modification timestamp (`mtime`), returning `None` if unavailable.
#[must_use]
pub fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

/// Atomically writes raw `content` bytes to `path` via a sibling temp file, `sync_all()`, and `rename`.
///
/// Returns the post-rename `mtime` of `path` so the caller can suppress self-triggered reloads.
pub fn atomic_write_bytes(path: &Path, content: &[u8]) -> io::Result<Option<SystemTime>> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = temp_path_for(path);
    let write_res = (|| -> io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(content)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        remove_temp_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = retry_io_op(RENAME_RETRY_ATTEMPTS, RENAME_RETRY_DELAY, || {
        fs::rename(&tmp_path, path)
    }) {
        remove_temp_file(&tmp_path);
        return Err(err);
    }

    Ok(file_mtime(path))
}

fn remove_temp_file(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            // Temporary file was already absent; nothing to clean up.
        }
        Err(err) => {
            log::warn!(
                "[config] failed to remove temp file {}: {err}",
                path.display()
            );
        }
    }
}

/// Atomically writes raw UTF-8 `content` to `path` via a sibling temp file, `sync_all()`, and `rename`.
///
/// Returns the post-rename `mtime` of `path` so the caller can suppress self-triggered reloads.
pub fn atomic_write_text(path: &Path, content: &str) -> io::Result<Option<SystemTime>> {
    atomic_write_bytes(path, content.as_bytes())
}

/// Atomically writes `cfg` as TOML to `path` via a sibling temp file, `sync_all()`, and `rename`.
///
/// Returns the post-rename `mtime` of `path` so the caller can suppress self-triggered reloads.
pub fn atomic_write_config(path: &Path, cfg: &AppConfig) -> io::Result<Option<SystemTime>> {
    let serialized = toml::to_string_pretty(cfg)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    atomic_write_text(path, &serialized)
}

/// Builds a temp file path in the same directory as `target` for atomic rename.
#[must_use]
pub fn temp_path_for(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.toml");
    let tmp_name = format!("{file_name}.tmp.{}", std::process::id());
    match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

/// Returns the sibling `.bak` path used to preserve an invalid `config.toml`.
#[must_use]
pub fn backup_config_path_for(target: &Path) -> PathBuf {
    let mut file_name = target
        .file_name()
        .map_or_else(|| "config.toml".into(), std::ffi::OsString::from);
    file_name.push(".bak");
    match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(file_name),
        _ => PathBuf::from(file_name),
    }
}

/// Copies the exact raw bytes of an invalid config file to its sibling `.bak` path.
pub fn backup_invalid_config(path: &Path) -> io::Result<PathBuf> {
    let raw = read_bytes_with_retry(path)?;
    let bak_path = backup_config_path_for(path);
    let _mtime = atomic_write_bytes(&bak_path, &raw)?;
    Ok(bak_path)
}
