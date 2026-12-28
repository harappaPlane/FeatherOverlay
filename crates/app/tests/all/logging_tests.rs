use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use app::logging::{
    DEFAULT_DEDUP_WINDOW, DEFAULT_LOG_REL_PATH, DEFAULT_MAX_LOG_BYTES, DedupDecision, ErrorDeduper,
    RotatingLogFile, rotated_backup_path,
};

const SUPPRESS: DedupDecision = DedupDecision::Suppress;
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let pid = std::process::id();
        let name = format!("vr_overlay_logging_{tag}_{pid}_{id}_{nanos}");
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

fn emit(suppressed_before: u64) -> DedupDecision {
    DedupDecision::Emit { suppressed_before }
}

fn read_log(path: &Path) -> String {
    fs::read_to_string(path).expect("read log file")
}

#[test]
fn logging_constants_match_contract() {
    assert_eq!(DEFAULT_LOG_REL_PATH, "logs/feather-overlay.log");
    assert_eq!(DEFAULT_MAX_LOG_BYTES, 5 * 1024 * 1024);
    assert_eq!(DEFAULT_DEDUP_WINDOW, Duration::from_secs(20));
}

#[test]
fn rotated_backup_path_appends_suffix_in_same_parent() {
    let nested = rotated_backup_path(Path::new("logs/feather-overlay.log"));
    assert_eq!(nested, PathBuf::from("logs/feather-overlay.log.1"));
    let app_backup = PathBuf::from("app.log.1");
    assert_eq!(rotated_backup_path(Path::new("app.log")), app_backup);
}

#[test]
fn rotating_log_file_open_creates_dirs_appends_and_tracks_existing_bytes() {
    let temp = TempDir::new("append");
    let log_path = temp.path().join("nested").join("logs").join("app.log");
    let backup_path = rotated_backup_path(&log_path);

    let mut file = RotatingLogFile::open(log_path.clone(), 1024).expect("open creates dirs");
    file.write_line("first\n").expect("write first");
    file.flush().expect("flush");
    drop(file);

    let mut reopened = RotatingLogFile::open(log_path.clone(), 10).expect("reopen");
    reopened.write_line("abcd").expect("append to exact max");
    assert!(!backup_path.exists(), "existing bytes must count");
    reopened.write_line("e").expect("overflow rotates");
    reopened.flush().expect("flush");
    drop(reopened);

    assert_eq!(read_log(&log_path), "e");
    assert_eq!(read_log(&backup_path), "first\nabcd");
}

#[test]
fn rotating_log_file_rotates_and_overwrites_preexisting_backup() {
    let temp = TempDir::new("rotate");
    let log_path = temp.path().join("test.log");
    let backup_path = temp.path().join("test.log.1");
    fs::write(&backup_path, "stale-backup\n").expect("seed stale backup");

    let mut file = RotatingLogFile::open(log_path.clone(), 10).expect("open");
    file.write_line("aaaa\n").expect("write 5 bytes");
    file.write_line("bbbb\n").expect("write to exact max");
    assert_eq!(read_log(&backup_path), "stale-backup\n");
    file.write_line("cccc\n").expect("exceed max and rotate");
    drop(file);

    assert_eq!(read_log(&log_path), "cccc\n");
    assert_eq!(read_log(&backup_path), "aaaa\nbbbb\n");
}

#[test]
fn rotating_log_file_writes_oversized_first_line_without_rotating() {
    let temp = TempDir::new("oversized");
    let log_path = temp.path().join("test.log");
    let backup_path = temp.path().join("test.log.1");

    let mut file = RotatingLogFile::open(log_path.clone(), 5).expect("open");
    file.write_line("0123456789\n").expect("oversized");
    assert!(!backup_path.exists(), "empty log must not rotate");
    assert_eq!(read_log(&log_path), "0123456789\n");

    file.write_line("x\n").expect("rotate oversized");
    drop(file);
    assert_eq!(read_log(&backup_path), "0123456789\n");
    assert_eq!(read_log(&log_path), "x\n");
}

#[test]
fn error_deduper_suppresses_within_window_and_emits_on_boundary() {
    let mut deduper = ErrorDeduper::new();
    let window = Duration::from_secs(5);
    let t0 = Instant::now();
    let secs = Duration::from_secs;
    let w = window;
    assert_eq!(deduper.check("rate.rs", 10, t0, w), emit(0));
    assert_eq!(deduper.check("rate.rs", 10, t0 + secs(2), w), SUPPRESS);
    assert_eq!(deduper.check("rate.rs", 10, t0 + secs(4), w), SUPPRESS);
    assert_eq!(deduper.check("rate.rs", 10, t0 + w, w), emit(2));
    assert_eq!(deduper.check("rate.rs", 10, t0 + w, w), SUPPRESS);
    assert_eq!(deduper.check("rate.rs", 10, t0 + w + w, w), emit(1));
}

#[test]
fn error_deduper_default_and_distinct_keys_do_not_suppress_each_other() {
    let mut deduper = ErrorDeduper::default();
    let window = Duration::from_secs(5);
    let t0 = Instant::now();
    let t1 = t0 + Duration::from_secs(1);
    assert_eq!(deduper.check("keys.rs", 1, t0, window), emit(0));
    assert_eq!(deduper.check("keys.rs", 2, t1, window), emit(0));
    assert_eq!(deduper.check("other.rs", 1, t1, window), emit(0));
    assert_eq!(deduper.check("keys.rs", 1, t1, window), SUPPRESS);
}

#[test]
fn error_deduper_evicts_oldest_slot_when_all_sixteen_are_full() {
    let mut deduper = ErrorDeduper::new();
    let window = Duration::from_secs(60);
    let t0 = Instant::now();
    let step = Duration::from_millis(1);
    for offset in 0..16u32 {
        let now = t0 + step * offset;
        assert_eq!(deduper.check("evict.rs", offset + 1, now, window), emit(0));
    }

    let t_evict = t0 + step * 16;
    assert_eq!(deduper.check("evict.rs", 17, t_evict, window), emit(0));
    let t_check = t0 + step * 17;
    assert_eq!(deduper.check("evict.rs", 2, t_check, window), SUPPRESS);
    assert_eq!(deduper.check("evict.rs", 1, t_check, window), emit(0));
}

#[test]
fn cli_help_and_version_exit_success_without_creating_logs_dir() {
    let temp = TempDir::new("cli_no_logs");
    for flag in ["--help", "--version"] {
        let output = Command::new(env!("CARGO_BIN_EXE_FeatherOverlay"))
            .arg(flag)
            .current_dir(temp.path())
            .output()
            .expect("run binary");
        assert!(output.status.success(), "{flag} must exit successfully");
        let logs = temp.path().join("logs");
        assert!(!logs.exists(), "{flag} must not create logs/");
    }
}

#[test]
fn emergency_logging_without_logger_does_not_panic_or_deadlock() {
    app::logging::write_panic_line("pre-init panic probe");
    app::logging::write_nonblocking_line("WARN", "pre-init warn probe");
}

#[test]
fn rotating_log_file_preserves_latest_backup_across_multiple_rotations() {
    let temp = TempDir::new("multi_rotate");
    let log_path = temp.path().join("test.log");
    let backup_path = rotated_backup_path(&log_path);
    let mut file = RotatingLogFile::open(log_path.clone(), 3).expect("open");
    file.write_line("one\n").expect("oversized first line");
    file.write_line("two\n").expect("first rotation");
    file.write_line("three\n").expect("second rotation");
    drop(file);
    assert_eq!(read_log(&log_path), "three\n");
    assert_eq!(read_log(&backup_path), "two\n");
}
