use std::io;

use log::LevelFilter;

use super::*;

#[test]
fn format_log_line_contains_timestamp_bracket_level_and_message() {
    let line = format_log_line("WARN", "disk full");
    assert!(line.starts_with('['));
    assert!(line.ends_with("] [WARN] disk full\n"));
    assert_eq!(line.find("] ["), Some(24));

    let stamp = &line[..25];
    assert_eq!(stamp.len(), 25);
    assert_eq!(stamp.as_bytes()[0], b'[');
    assert_eq!(stamp.as_bytes()[24], b']');
    for (idx, sep) in [
        (5, b'-'),
        (8, b'-'),
        (11, b' '),
        (14, b':'),
        (17, b':'),
        (20, b'.'),
    ] {
        assert_eq!(stamp.as_bytes()[idx], sep, "separator at {idx}");
    }
    for idx in [1, 2, 3, 4, 6, 7, 9, 10, 12, 13, 15, 16, 18, 19, 21, 22, 23] {
        assert!(
            stamp.as_bytes()[idx].is_ascii_digit(),
            "digit expected at {idx}"
        );
    }
}

#[test]
fn format_file_error_formats_action_and_io_error_exactly() {
    let err = io::Error::other("disk full");
    assert_eq!(
        format_file_error("write log file", &err),
        "[log] failed to write log file: disk full\n"
    );
    let flush_err = io::Error::other("busy");
    assert_eq!(
        format_file_error("flush log file", &flush_err),
        "[log] failed to flush log file: busy\n"
    );
}

#[test]
fn parse_level_filter_str_maps_all_known_levels() {
    for (raw, expected) in [
        ("debug", LevelFilter::Debug),
        ("trace", LevelFilter::Trace),
        ("warn", LevelFilter::Warn),
        ("error", LevelFilter::Error),
        ("off", LevelFilter::Off),
    ] {
        assert_eq!(parse_level_filter_str(raw), expected, "raw={raw}");
    }
}

#[test]
fn parse_level_filter_str_normalizes_case_and_whitespace() {
    assert_eq!(parse_level_filter_str("  DEBUG  "), LevelFilter::Debug);
    assert_eq!(parse_level_filter_str("Trace"), LevelFilter::Trace);
    assert_eq!(parse_level_filter_str("WARN"), LevelFilter::Warn);
    assert_eq!(parse_level_filter_str("Error"), LevelFilter::Error);
    assert_eq!(parse_level_filter_str("OFF"), LevelFilter::Off);
}

#[test]
fn parse_level_filter_str_falls_back_to_info_for_unknown_or_empty() {
    assert_eq!(parse_level_filter_str("invalid"), LevelFilter::Info);
    assert_eq!(parse_level_filter_str(""), LevelFilter::Info);
    assert_eq!(parse_level_filter_str("  "), LevelFilter::Info);
    assert_eq!(parse_level_filter_str("info"), LevelFilter::Info);
}
