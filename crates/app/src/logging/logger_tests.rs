use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use super::{
    ErrorDeduper, LOGGER, LoggerState, RotatingLogFile, format_record_message, is_level_enabled,
    lock_state, record_file_error, write_file_line, write_nonblocking_line, write_panic_line,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!("vr_overlay_logger_{tag}_{}_{nanos}", std::process::id());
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

fn state_with_file(temp: &TempDir) -> LoggerState {
    let path = temp.path().join("app.log");
    let file = RotatingLogFile::open(path, 1024).expect("open rotating log");
    LoggerState {
        file: Some(file),
        deduper: ErrorDeduper::new(),
        file_error_reported: false,
    }
}

#[test]
fn is_level_enabled_respects_severity_ordering_and_off() {
    let levels = [
        (Level::Error, 1usize),
        (Level::Warn, 2),
        (Level::Info, 3),
        (Level::Debug, 4),
        (Level::Trace, 5),
    ];
    let filters = [
        (LevelFilter::Off, 0usize),
        (LevelFilter::Error, 1),
        (LevelFilter::Warn, 2),
        (LevelFilter::Info, 3),
        (LevelFilter::Debug, 4),
        (LevelFilter::Trace, 5),
    ];
    for (level, level_rank) in levels {
        for (filter, filter_rank) in filters {
            assert_eq!(
                is_level_enabled(level, filter),
                level_rank <= filter_rank,
                "level={level:?} filter={filter:?}"
            );
        }
    }
}

#[test]
fn format_record_message_appends_suppressed_suffix_only_when_positive() {
    let args = format_args!("disk full");
    assert_eq!(format_record_message(&args, 0), "disk full");
    assert_eq!(
        format_record_message(&args, 1),
        "disk full (suppressed 1 repeats)"
    );
    assert_eq!(
        format_record_message(&args, 42),
        "disk full (suppressed 42 repeats)"
    );
}

#[test]
fn record_file_error_reports_once_while_flag_is_set() {
    let mut state = LoggerState {
        file: None,
        deduper: ErrorDeduper::new(),
        file_error_reported: false,
    };
    let first = record_file_error(&mut state, "flush log file", io::Error::other("boom"))
        .expect("first error must be reported");
    assert_eq!(first.action, "flush log file");
    assert_eq!(first.err.to_string(), "boom");
    assert!(state.file_error_reported);
    assert!(
        record_file_error(&mut state, "write log file", io::Error::other("second")).is_none(),
        "repeated error must be suppressed while flag is set"
    );
}

#[test]
fn write_file_line_resets_error_flag_after_success() {
    let temp = TempDir::new("reset");
    let mut state = state_with_file(&temp);
    state.file_error_reported = true;

    assert!(write_file_line(&mut state, "first line\n").is_none());
    assert!(!state.file_error_reported, "success must clear error flag");

    let reported = record_file_error(&mut state, "write log file", io::Error::other("later"))
        .expect("independent later error must be reported again");
    assert_eq!(reported.action, "write log file");
    assert_eq!(reported.err.to_string(), "later");
}

struct StateGuard {
    prev_max: LevelFilter,
}

impl StateGuard {
    fn install(temp: &TempDir) -> Self {
        let prev_max = log::max_level();
        let path = temp.path().join("app.log");
        let file = RotatingLogFile::open(path, 1024).expect("open rotating log");
        {
            let mut state = lock_state();
            state.file = Some(file);
            state.deduper = ErrorDeduper::new();
            state.file_error_reported = false;
        }
        Self { prev_max }
    }
}

impl Drop for StateGuard {
    fn drop(&mut self) {
        log::set_max_level(self.prev_max);
        let mut state = lock_state();
        state.file = None;
        state.deduper = ErrorDeduper::new();
        state.file_error_reported = false;
    }
}

#[test]
fn app_logger_and_nonblocking_helpers_write_to_active_file() {
    let temp = TempDir::new("app_logger");
    let log_path = temp.path().join("app.log");
    let _guard = StateGuard::install(&temp);

    log::set_max_level(LevelFilter::Info);
    assert!(LOGGER.enabled(&Metadata::builder().level(Level::Warn).build()));
    assert!(!LOGGER.enabled(&Metadata::builder().level(Level::Debug).build()));

    LOGGER.log(
        &Record::builder()
            .level(Level::Warn)
            .file_static(Some("logger_unit_warn.rs"))
            .line(Some(1))
            .args(format_args!("warn-visible"))
            .build(),
    );
    LOGGER.log(
        &Record::builder()
            .level(Level::Debug)
            .file_static(Some("logger_unit_debug.rs"))
            .line(Some(2))
            .args(format_args!("debug-filtered"))
            .build(),
    );
    write_nonblocking_line("WARN", "nb-entry");
    write_panic_line("panic-entry");

    let content = fs::read_to_string(&log_path).expect("read log file");
    assert!(content.contains("[WARN] warn-visible\n"), "{content}");
    assert!(!content.contains("debug-filtered"), "{content}");
    assert!(content.contains("[WARN] nb-entry\n"), "{content}");
    assert!(content.contains("[PANIC] panic-entry\n"), "{content}");
}
