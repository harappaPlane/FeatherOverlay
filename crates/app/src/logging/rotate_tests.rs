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
        let name = format!("vr_overlay_rotate_{tag}_{}_{nanos}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read file")
}

#[test]
fn write_line_does_not_rotate_at_exact_max_bytes_boundary() {
    let temp = TempDir::new("boundary");
    let log_path = temp.0.join("app.log");
    let backup = rotated_backup_path(&log_path);
    let mut log = RotatingLogFile::open(log_path.clone(), 16).expect("open");

    log.write_line("12345678").expect("first half");
    log.write_line("abcdefgh").expect("exact boundary stays");
    assert!(!backup.exists(), "exact max_bytes must not rotate");
    assert_eq!(read(&log_path), "12345678abcdefgh");

    log.write_line("!").expect("overflow rotates");
    assert_eq!(read(&backup), "12345678abcdefgh");
    assert_eq!(read(&log_path), "!");
}

#[test]
fn rotation_failure_reopens_append_and_recovers_after_blocker_removed() {
    let temp = TempDir::new("reopen");
    let log_path = temp.0.join("app.log");
    let backup = rotated_backup_path(&log_path);
    let mut log = RotatingLogFile::open(log_path.clone(), 10).expect("open");
    log.write_line("abcdef").expect("seed initial content");

    fs::create_dir(&backup).expect("blocker dir at backup path");
    assert!(log.write_line("ghijkl").is_err(), "rotation must fail");
    assert!(log.file.is_some(), "active handle must be reopened");
    assert_eq!(log.bytes_written, 6);

    log.write_line("x").expect("append while blocked");
    assert_eq!(read(&log_path), "abcdefx");

    fs::remove_dir(&backup).expect("remove blocker dir");
    log.write_line("123456").expect("rotate after unblock");
    assert_eq!(read(&backup), "abcdefx");
    assert_eq!(read(&log_path), "123456");
}

#[test]
fn is_transient_error_matches_retryable_kinds_and_raw_codes() {
    for kind in [
        io::ErrorKind::PermissionDenied,
        io::ErrorKind::WouldBlock,
        io::ErrorKind::AlreadyExists,
    ] {
        assert!(is_transient_error(&io::Error::from(kind)), "{kind:?}");
    }
    for raw in [32, 33, 183] {
        let err = io::Error::from_raw_os_error(raw);
        assert!(is_transient_error(&err), "raw {raw}");
    }
    for kind in [
        io::ErrorKind::NotFound,
        io::ErrorKind::InvalidInput,
        io::ErrorKind::Other,
    ] {
        assert!(!is_transient_error(&io::Error::from(kind)), "{kind:?}");
    }
    for raw in [0, 2, 123] {
        let err = io::Error::from_raw_os_error(raw);
        assert!(!is_transient_error(&err), "raw {raw}");
    }
}

#[test]
fn retry_fs_op_retries_transient_errors_then_succeeds() {
    let mut attempts = 0usize;
    let result = retry_fs_op(|| {
        attempts += 1;
        if attempts < 3 {
            Err(io::Error::from(io::ErrorKind::WouldBlock))
        } else {
            Ok(7u32)
        }
    });
    assert_eq!(result.expect("eventually succeeds"), 7);
    assert_eq!(attempts, 3);
}

#[test]
fn retry_fs_op_exhausts_exact_attempt_budget_and_returns_last_error() {
    let mut attempts = 0usize;
    let err = retry_fs_op(|| -> io::Result<()> {
        attempts += 1;
        Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            format!("attempt {attempts}"),
        ))
    })
    .expect_err("persistent error must be returned");
    assert_eq!(attempts, ROTATE_RETRY_ATTEMPTS);
    assert_eq!(err.kind(), io::ErrorKind::WouldBlock);
    assert_eq!(err.to_string(), format!("attempt {ROTATE_RETRY_ATTEMPTS}"));
}

#[test]
fn retry_fs_op_stops_immediately_on_non_transient_error() {
    let mut attempts = 0usize;
    let err = retry_fs_op(|| -> io::Result<()> {
        attempts += 1;
        Err(io::Error::new(io::ErrorKind::NotFound, "missing"))
    })
    .expect_err("non-transient error must stop immediately");
    assert_eq!(attempts, 1);
    assert_eq!(err.kind(), io::ErrorKind::NotFound);
    assert_eq!(err.to_string(), "missing");
}

#[test]
fn rename_to_backup_treats_missing_source_as_ok() {
    let temp = TempDir::new("missing_src");
    let log_path = temp.0.join("app.log");
    let mut log = RotatingLogFile::open(log_path.clone(), 16).expect("open");
    log.file = None;
    fs::remove_file(&log_path).expect("remove source");
    let backup = rotated_backup_path(&log_path);
    log.rename_to_backup(&backup).expect("missing source is ok");
    assert!(!backup.exists());
}

#[test]
fn rename_to_backup_replaces_file_and_reports_blocker_directory() {
    let temp = TempDir::new("rename_paths");
    let log_path = temp.0.join("app.log");
    let backup = rotated_backup_path(&log_path);
    let mut log = RotatingLogFile::open(log_path.clone(), 16).expect("open");
    log.file = None;
    fs::write(&log_path, "fresh").expect("seed source");
    fs::write(&backup, "stale").expect("seed existing backup file");

    log.rename_to_backup(&backup).expect("replaced");
    assert!(!log_path.exists());
    assert_eq!(read(&backup), "fresh");

    fs::remove_file(&backup).expect("clear backup file");
    fs::write(&log_path, "next").expect("seed source again");
    fs::create_dir(&backup).expect("blocker dir at backup path");
    assert!(log.rename_to_backup(&backup).is_err(), "blocker must fail");
    assert!(log_path.exists(), "source must remain when rename fails");

    fs::remove_dir(&backup).expect("remove blocker dir");
    log.rename_to_backup(&backup).expect("rename after unblock");
    assert_eq!(read(&backup), "next");
}
