//! Structured file + stderr logging with rotation and error/warn deduplication.

mod dedup;
mod logger;
mod output;
mod rotate;

pub use self::dedup::{DedupDecision, ErrorDeduper};
pub use self::logger::{init_default_logger, write_nonblocking_line, write_panic_line};
pub use self::rotate::{RotatingLogFile, rotated_backup_path};

use std::time::Duration;

/// Default log file path relative to the executable directory.
pub const DEFAULT_LOG_REL_PATH: &str = "logs/feather-overlay.log";
/// Default maximum log file size before rotation (5 MiB).
pub const DEFAULT_MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
/// Default suppression window for repeated `Error`/`Warn` call sites (20 seconds).
pub const DEFAULT_DEDUP_WINDOW: Duration = Duration::from_secs(20);
