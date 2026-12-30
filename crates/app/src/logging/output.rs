use std::io::{self, Write};

use log::LevelFilter;
use windows::Win32::System::SystemInformation::GetLocalTime;

pub(super) fn format_log_line(level: &str, message: &str) -> String {
    // SAFETY: `GetLocalTime` writes the current local time into the returned struct.
    let now = unsafe { GetLocalTime() };
    format!(
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}] [{}] {}\n",
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
        now.wMilliseconds,
        level,
        message
    )
}

pub(super) fn format_file_error(action: &str, err: &io::Error) -> String {
    format!("[log] failed to {action}: {err}\n")
}

pub(super) fn write_stderr(text: &str) {
    let stderr = io::stderr();
    let mut lock = stderr.lock();
    if lock.write_all(text.as_bytes()).is_err() {
        // No alternate diagnostic sink exists when stderr itself fails.
    }
}

fn parse_level_filter_str(raw: &str) -> LevelFilter {
    match raw.trim().to_ascii_lowercase().as_str() {
        "debug" => LevelFilter::Debug,
        "trace" => LevelFilter::Trace,
        "warn" => LevelFilter::Warn,
        "error" => LevelFilter::Error,
        "off" => LevelFilter::Off,
        _ => LevelFilter::Info,
    }
}

pub(super) fn parse_level_filter() -> LevelFilter {
    let Ok(raw) = std::env::var("FEATHER_LOG") else {
        return LevelFilter::Info;
    };
    parse_level_filter_str(&raw)
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;
