//! Pack H tests for `config_watcher::retry_io_op` and `runtime::UiRebuildBackoff`.

use std::io;
use std::time::Duration;

use app::config_watcher::retry_io_op;
use app::runtime::{UI_REBUILD_BACKOFF_MS, UiRebuildBackoff};

#[test]
fn retry_io_op_retries_transient_errors_and_succeeds_on_third_attempt() {
    let mut calls = 0usize;
    let result: io::Result<()> = retry_io_op(3, Duration::from_millis(1), || {
        calls += 1;
        match calls {
            1 => Err(io::Error::new(io::ErrorKind::WouldBlock, "locked")),
            2 => Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
            _ => Ok(()),
        }
    });

    assert_eq!(calls, 3, "must succeed on exactly the 3rd attempt");
    result.expect("3rd attempt should succeed");
}

#[test]
fn retry_io_op_returns_last_error_after_exhausting_all_attempts() {
    let mut calls = 0usize;
    let result: io::Result<()> = retry_io_op(4, Duration::from_millis(1), || {
        calls += 1;
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("attempt {calls}"),
        ))
    });

    assert_eq!(calls, 4, "all configured attempts must run");
    let err = result.expect_err("all attempts failed");
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    assert!(
        err.to_string().contains("attempt 4"),
        "must return the last error, got: {err}"
    );
}

#[test]
fn retry_io_op_zero_attempts_still_runs_once() {
    let mut calls = 0usize;
    let ok: io::Result<()> = retry_io_op(0, Duration::from_millis(1), || {
        calls += 1;
        Ok(())
    });
    assert_eq!(calls, 1, "attempts == 0 must still perform one attempt");
    ok.expect("single attempt should succeed");

    let mut fail_calls = 0usize;
    let err: io::Result<()> = retry_io_op(0, Duration::from_millis(1), || {
        fail_calls += 1;
        Err(io::Error::new(io::ErrorKind::WouldBlock, "still locked"))
    });
    assert_eq!(fail_calls, 1);
    assert_eq!(
        err.expect_err("single attempt should fail").kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn ui_rebuild_backoff_window_rate_limits_logs_and_resets() {
    const { assert!(UI_REBUILD_BACKOFF_MS > 0, "backoff must be positive") };
    let mut backoff = UiRebuildBackoff::new();
    assert_eq!(backoff.failure_streak(), 0);
    assert!(backoff.should_attempt(0));
    assert!(backoff.should_attempt(50));

    // 1st failure logs immediately and suppresses retries for the full window.
    assert!(backoff.record_failure(1000), "1st failure must log");
    assert_eq!(backoff.failure_streak(), 1);
    let window_end = 1000 + UI_REBUILD_BACKOFF_MS;
    assert!(!backoff.should_attempt(1000));
    assert!(!backoff.should_attempt(window_end - 1));
    assert!(backoff.should_attempt(window_end));

    // Failures 2..=7 are log-suppressed and each re-arms the backoff window.
    for streak in 2..=7 {
        let now = 1000 + streak * UI_REBUILD_BACKOFF_MS;
        assert!(
            !backoff.record_failure(now),
            "failure {streak} log must be suppressed"
        );
        assert_eq!(backoff.failure_streak(), streak);
        assert!(!backoff.should_attempt(now + UI_REBUILD_BACKOFF_MS - 1));
        assert!(backoff.should_attempt(now + UI_REBUILD_BACKOFF_MS));
    }

    // 8th failure emits the rate-limited log; 9th is suppressed again.
    let eighth = 1000 + 8 * UI_REBUILD_BACKOFF_MS;
    assert!(backoff.record_failure(eighth), "8th failure must log");
    assert_eq!(backoff.failure_streak(), 8);
    let ninth = eighth + UI_REBUILD_BACKOFF_MS;
    assert!(
        !backoff.record_failure(ninth),
        "9th failure must be suppressed"
    );
    assert_eq!(backoff.failure_streak(), 9);

    backoff.reset();
    assert_eq!(backoff.failure_streak(), 0);
    assert!(backoff.should_attempt(0));
    assert!(backoff.should_attempt(ninth));
    assert!(
        backoff.record_failure(0),
        "first failure after reset logs again"
    );
    assert_eq!(backoff.failure_streak(), 1);
}
