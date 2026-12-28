use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ROTATE_RETRY_ATTEMPTS: usize = 5;
const ROTATE_RETRY_DELAY: Duration = Duration::from_millis(10);

/// Returns `<filename>.1` in the same parent directory as `path`.
#[must_use]
pub fn rotated_backup_path(path: &Path) -> PathBuf {
    let mut raw = path.as_os_str().to_os_string();
    raw.push(".1");
    PathBuf::from(raw)
}

/// Append-only log file that rotates to `<path>.1` before exceeding `max_bytes`.
#[derive(Debug)]
pub struct RotatingLogFile {
    path: PathBuf,
    file: Option<File>,
    max_bytes: u64,
    bytes_written: u64,
}

impl RotatingLogFile {
    /// Creates missing parent directories, opens `path` in append mode, and
    /// initializes the tracked byte count from the existing file length.
    pub fn open(path: PathBuf, max_bytes: u64) -> io::Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let bytes_written = file.metadata()?.len();
        Ok(Self {
            path,
            file: Some(file),
            max_bytes,
            bytes_written,
        })
    }

    /// Writes `line`, rotating to `<path>.1` first when appending would exceed `max_bytes`.
    pub fn write_line(&mut self, line: &str) -> io::Result<()> {
        let line_len = line.len() as u64;
        if self.max_bytes > 0
            && self.bytes_written > 0
            && self.bytes_written.saturating_add(line_len) > self.max_bytes
        {
            self.rotate()?;
        }
        if self.file.is_none() {
            self.reopen_append()?;
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("rotating log file is closed"))?;
        file.write_all(line.as_bytes())?;
        file.flush()?;
        self.bytes_written = self.bytes_written.saturating_add(line_len);
        Ok(())
    }

    /// Flushes buffered data to the active log file.
    pub fn flush(&mut self) -> io::Result<()> {
        match self.file.as_mut() {
            Some(file) => file.flush(),
            None => Ok(()),
        }
    }

    fn reopen_append(&mut self) -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.bytes_written = file.metadata()?.len();
        self.file = Some(file);
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        if let Some(file) = self.file.as_mut() {
            file.flush()?;
        }
        // Drop the active handle first so Windows permits renaming the file.
        self.file = None;
        let backup = rotated_backup_path(&self.path);
        let result = self
            .rename_to_backup(&backup)
            .and_then(|()| self.open_fresh());
        if let Err(err) = result {
            if let Err(reopen_err) = self.reopen_append() {
                let kind = err.kind();
                return Err(io::Error::new(
                    kind,
                    format!("{err} (reopen failed: {reopen_err})"),
                ));
            }
            return Err(err);
        }
        Ok(())
    }

    fn rename_to_backup(&self, backup: &Path) -> io::Result<()> {
        rename_to_backup_with(
            || fs::rename(&self.path, backup),
            || fs::remove_file(backup),
            backup.exists(),
        )
    }

    fn open_fresh(&mut self) -> io::Result<()> {
        let fresh = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)?;
        self.file = Some(fresh);
        self.bytes_written = 0;
        Ok(())
    }
}

fn rename_to_backup_with(
    mut rename_op: impl FnMut() -> io::Result<()>,
    mut remove_op: impl FnMut() -> io::Result<()>,
    backup_exists: bool,
) -> io::Result<()> {
    match retry_fs_op(&mut rename_op) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err)
            if backup_exists
                && (matches!(
                    err.kind(),
                    io::ErrorKind::AlreadyExists | io::ErrorKind::PermissionDenied
                ) || err.raw_os_error() == Some(183)) =>
        {
            retry_fs_op(|| match remove_op() {
                Ok(()) => Ok(()),
                Err(remove_err) if remove_err.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(remove_err) => Err(remove_err),
            })?;
            retry_fs_op(&mut rename_op)
        }
        Err(err) => Err(err),
    }
}

fn is_transient_error(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::WouldBlock | io::ErrorKind::AlreadyExists
    ) || matches!(err.raw_os_error(), Some(32 | 33 | 183))
}

fn retry_fs_op<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut attempt = 0usize;
    loop {
        match op() {
            Ok(value) => return Ok(value),
            Err(err) if attempt + 1 < ROTATE_RETRY_ATTEMPTS && is_transient_error(&err) => {
                attempt += 1;
                std::thread::sleep(ROTATE_RETRY_DELAY);
            }
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
#[path = "rotate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rotate_backup_tests.rs"]
mod backup_tests;
