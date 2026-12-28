use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::Instant;

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::runtime::resolve_runtime_path;

use super::output::{format_file_error, format_log_line, parse_level_filter, write_stderr};
use super::rotate::RotatingLogFile;
use super::{
    DEFAULT_DEDUP_WINDOW, DEFAULT_LOG_REL_PATH, DEFAULT_MAX_LOG_BYTES, DedupDecision, ErrorDeduper,
};

struct LoggerState {
    file: Option<RotatingLogFile>,
    deduper: ErrorDeduper,
    file_error_reported: bool,
}

struct FileError {
    action: &'static str,
    err: io::Error,
}

struct AppLogger;

static LOGGER: AppLogger = AppLogger;

static STATE: Mutex<LoggerState> = Mutex::new(LoggerState {
    file: None,
    deduper: ErrorDeduper::new(),
    file_error_reported: false,
});

static LOGGER_INIT: OnceLock<()> = OnceLock::new();

fn lock_state() -> MutexGuard<'static, LoggerState> {
    match STATE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Resolves and opens the default rotating log file, then installs the global logger.
///
/// Returns `Some(log_path)` on the first call and `None` on subsequent calls.
pub fn init_default_logger() -> Option<PathBuf> {
    if LOGGER_INIT.set(()).is_err() {
        return None;
    }
    let path = resolve_runtime_path(Path::new(DEFAULT_LOG_REL_PATH), false);
    let file = match RotatingLogFile::open(path.clone(), DEFAULT_MAX_LOG_BYTES) {
        Ok(file) => Some(file),
        Err(err) => {
            let report = format!("[log] failed to open log file {}: {err}\n", path.display());
            write_stderr(&report);
            None
        }
    };
    lock_state().file = file;
    if let Err(err) = log::set_logger(&LOGGER) {
        lock_state().file = None;
        write_stderr(&format!("[log] failed to install global logger: {err}\n"));
    }
    log::set_max_level(parse_level_filter());
    Some(path)
}

/// Writes `msg` with `level` to stderr and, without blocking on the state mutex, to the log file.
pub fn write_nonblocking_line(level: &str, msg: &str) {
    let line = format_log_line(level, msg);
    write_stderr(&line);
    let file_err = match STATE.try_lock() {
        Ok(mut state) => write_file_line(&mut state, &line),
        Err(TryLockError::Poisoned(poisoned)) => {
            let mut state = poisoned.into_inner();
            write_file_line(&mut state, &line)
        }
        Err(TryLockError::WouldBlock) => None,
    };
    report_io_error(file_err);
}

/// Writes a panic line to stderr and (without blocking) to the active log file.
pub fn write_panic_line(msg: &str) {
    write_nonblocking_line("PANIC", msg);
}

impl Log for AppLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        is_level_enabled(metadata.level(), log::max_level())
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = record.level();
        let mut suppressed_before = 0u64;
        if matches!(level, Level::Error | Level::Warn) {
            let file = record.file_static().unwrap_or_else(|| record.target());
            let decision = {
                let mut state = lock_state();
                state.deduper.check_str(
                    file,
                    record.line().unwrap_or(0),
                    Instant::now(),
                    DEFAULT_DEDUP_WINDOW,
                )
            };
            match decision {
                DedupDecision::Suppress => return,
                DedupDecision::Emit {
                    suppressed_before: count,
                } => suppressed_before = count,
            }
        }
        let message = format_record_message(record.args(), suppressed_before);
        let line = format_log_line(level.as_str(), &message);
        write_stderr(&line);
        let file_err = {
            let mut state = lock_state();
            write_file_line(&mut state, &line)
        };
        report_io_error(file_err);
    }

    fn flush(&self) {
        let file_err = {
            let mut state = lock_state();
            let result = state.file.as_mut().map(|file| file.flush());
            match result {
                Some(Ok(())) | None => None,
                Some(Err(err)) => record_file_error(&mut state, "flush log file", err),
            }
        };
        report_io_error(file_err);
    }
}

fn is_level_enabled(level: Level, max_level: LevelFilter) -> bool {
    level <= max_level
}

fn format_record_message(args: &std::fmt::Arguments<'_>, suppressed_before: u64) -> String {
    let mut message = args.to_string();
    if suppressed_before > 0 {
        message.push_str(&format!(" (suppressed {suppressed_before} repeats)"));
    }
    message
}

fn write_file_line(state: &mut LoggerState, line: &str) -> Option<FileError> {
    let result = state.file.as_mut()?.write_line(line);
    match result {
        Ok(()) => {
            state.file_error_reported = false;
            None
        }
        Err(err) => record_file_error(state, "write log file", err),
    }
}

fn record_file_error(
    state: &mut LoggerState,
    action: &'static str,
    err: io::Error,
) -> Option<FileError> {
    if state.file_error_reported {
        return None;
    }
    state.file_error_reported = true;
    Some(FileError { action, err })
}

fn report_io_error(err: Option<FileError>) {
    if let Some(err) = err {
        write_stderr(&format_file_error(err.action, &err.err));
    }
}

#[cfg(test)]
#[path = "logger_tests.rs"]
mod tests;
