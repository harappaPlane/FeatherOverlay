use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!(
            "vr_overlay_rotate_backup_{tag}_{}_{nanos}",
            std::process::id()
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn max_bytes_zero_disables_rotation() {
    let temp = TempDir::new("zero_max");
    let log_path = temp.path().join("app.log");
    let backup = rotated_backup_path(&log_path);
    let mut log = RotatingLogFile::open(log_path.clone(), 0).expect("open");

    log.write_line("first\n").expect("first line");
    log.write_line("second\n").expect("second line");

    assert!(!backup.exists(), "zero max_bytes must never rotate");
    assert_eq!(
        fs::read_to_string(&log_path).expect("read log"),
        "first\nsecond\n"
    );
}

#[test]
fn open_fresh_truncates_and_resets_bytes_written() {
    let temp = TempDir::new("open_fresh");
    let log_path = temp.path().join("app.log");
    fs::write(&log_path, "existing-content").expect("seed existing content");
    let mut log = RotatingLogFile::open(log_path.clone(), 100).expect("open");

    log.file = None;
    log.bytes_written = 16;
    log.open_fresh().expect("open_fresh");

    assert!(log.file.is_some(), "open_fresh must install a new handle");
    assert_eq!(log.bytes_written, 0);
    assert_eq!(fs::read_to_string(&log_path).expect("read log"), "");
}

fn fallback_until_removed(
    make_err: impl Fn() -> io::Error,
    backup_exists: bool,
) -> (io::Result<()>, usize) {
    let removed = Cell::new(false);
    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || {
            if removed.get() {
                Ok(())
            } else {
                Err(make_err())
            }
        },
        || {
            remove_calls.set(remove_calls.get() + 1);
            removed.set(true);
            Ok(())
        },
        backup_exists,
    );
    (result, remove_calls.get())
}

#[test]
fn rename_to_backup_with_branch_matrix() {
    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || Err(io::Error::from(io::ErrorKind::NotFound)),
        || {
            remove_calls.set(remove_calls.get() + 1);
            Ok(())
        },
        true,
    );
    assert!(result.is_ok(), "missing source is treated as ok");
    assert_eq!(remove_calls.get(), 0);

    let fallback_errors: [fn() -> io::Error; 3] = [
        || io::Error::from(io::ErrorKind::AlreadyExists),
        || io::Error::from(io::ErrorKind::PermissionDenied),
        || io::Error::from_raw_os_error(183),
    ];
    for make_err in fallback_errors {
        let (result, calls) = fallback_until_removed(make_err, true);
        assert!(result.is_ok());
        assert_eq!(calls, 1, "fallback must remove existing backup once");
    }

    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || Err(io::Error::new(io::ErrorKind::InvalidInput, "bad")),
        || {
            remove_calls.set(remove_calls.get() + 1);
            Ok(())
        },
        true,
    );
    assert!(result.is_err());
    assert_eq!(remove_calls.get(), 0);

    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || Err(io::Error::from_raw_os_error(32)),
        || {
            remove_calls.set(remove_calls.get() + 1);
            Ok(())
        },
        true,
    );
    assert!(result.is_err());
    assert_eq!(remove_calls.get(), 0);

    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || Err(io::Error::from(io::ErrorKind::AlreadyExists)),
        || {
            remove_calls.set(remove_calls.get() + 1);
            Ok(())
        },
        false,
    );
    assert!(result.is_err());
    assert_eq!(remove_calls.get(), 0);

    let removed = Cell::new(false);
    let rename_calls = Cell::new(0usize);
    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || {
            rename_calls.set(rename_calls.get() + 1);
            if removed.get() {
                Ok(())
            } else {
                Err(io::Error::from(io::ErrorKind::AlreadyExists))
            }
        },
        || {
            remove_calls.set(remove_calls.get() + 1);
            removed.set(true);
            Err(io::Error::from(io::ErrorKind::NotFound))
        },
        true,
    );
    assert!(result.is_ok(), "missing backup is treated as removed");
    assert_eq!(remove_calls.get(), 1);
    assert_eq!(rename_calls.get(), ROTATE_RETRY_ATTEMPTS + 1);

    let rename_calls = Cell::new(0usize);
    let remove_calls = Cell::new(0usize);
    let result = rename_to_backup_with(
        || {
            rename_calls.set(rename_calls.get() + 1);
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        },
        || {
            remove_calls.set(remove_calls.get() + 1);
            Err(io::Error::new(io::ErrorKind::InvalidInput, "cannot remove"))
        },
        true,
    );
    assert!(result.is_err());
    assert_eq!(remove_calls.get(), 1);
    assert_eq!(
        rename_calls.get(),
        ROTATE_RETRY_ATTEMPTS,
        "rename must not be retried after remove_op fails"
    );
}
