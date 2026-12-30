use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use domain::MediaControlCmd;
use platform_win::MediaService;
use platform_win::media::{compute_seek_target_100ns, compute_timeline_state};

const TICKS_PER_SEC: i64 = 10_000_000;

fn secs(value: i64) -> i64 {
    value * TICKS_PER_SEC
}

#[test]
fn timeline_playing_advances_position_and_clamps_to_duration() {
    let start = secs(10);
    let end = secs(130);
    assert_eq!(
        compute_timeline_state(start, end, start + secs(30), true, 2.5),
        (true, 32, 120)
    );
    // Position beyond the end is clamped to the total duration.
    assert_eq!(
        compute_timeline_state(start, end, end + secs(10), true, 5.0),
        (true, 120, 120)
    );
    // Advancing from near the end saturates at duration instead of overshooting.
    assert_eq!(
        compute_timeline_state(start, end, end - secs(1), true, 60.0),
        (true, 120, 120)
    );
}

#[test]
fn timeline_paused_does_not_advance_even_with_elapsed() {
    let start = secs(10);
    let end = secs(130);
    assert_eq!(
        compute_timeline_state(start, end, start + secs(30), false, 5.0),
        (true, 30, 120)
    );
    assert_eq!(
        compute_timeline_state(start, end, start + secs(30), false, 1e9),
        (true, 30, 120)
    );
}

#[test]
fn timeline_live_or_invalid_returns_disabled_zeroes() {
    let invalid = [
        (secs(10), secs(10), secs(10)),   // end == start (live stream)
        (secs(20), secs(10), secs(15)),   // end < start
        (secs(0), secs(0), secs(0)),      // end == 0
        (secs(-30), secs(-5), secs(-10)), // negative end
        (secs(-20), secs(0), secs(-5)),   // end == 0 with negative start
    ];
    for (start, end, pos) in invalid {
        assert_eq!(
            compute_timeline_state(start, end, pos, true, 3.0),
            (false, 0, 0),
            "start={start} end={end} pos={pos}"
        );
    }
}

#[test]
fn timeline_sanitizes_elapsed_and_clamps_position_bounds() {
    let start = secs(10);
    let end = secs(130);
    let pos = start + secs(30);
    // Negative, NaN, and +inf elapsed values are treated as 0.0.
    for elapsed in [-10.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            compute_timeline_state(start, end, pos, true, elapsed),
            (true, 30, 120),
            "elapsed={elapsed}"
        );
    }
    // Position before start clamps to zero.
    assert_eq!(
        compute_timeline_state(start, end, start - secs(5), true, 0.0),
        (true, 0, 120)
    );
    assert_eq!(
        compute_timeline_state(secs(100), secs(200), secs(0), false, 0.0),
        (true, 0, 100)
    );
    // Huge finite elapsed still clamps to duration.
    assert_eq!(
        compute_timeline_state(start, end, pos, true, 1e300),
        (true, 120, 120)
    );
}

#[test]
fn seek_target_maps_valid_ratios_linearly() {
    let start = secs(10);
    let end = secs(110);
    assert_eq!(compute_seek_target_100ns(start, end, 0.0), Some(start));
    assert_eq!(compute_seek_target_100ns(start, end, 0.25), Some(secs(35)));
    assert_eq!(compute_seek_target_100ns(start, end, 0.5), Some(secs(60)));
    assert_eq!(compute_seek_target_100ns(start, end, 1.0), Some(end));
    // Negative start coordinate is valid as long as the timeline ends > 0.
    assert_eq!(compute_seek_target_100ns(secs(-10), secs(10), 0.5), Some(0));
}

#[test]
fn seek_target_clamps_out_of_range_ratios() {
    let start = secs(10);
    let end = secs(110);
    assert_eq!(compute_seek_target_100ns(start, end, -0.5), Some(start));
    assert_eq!(compute_seek_target_100ns(start, end, 1.5), Some(end));
    assert_eq!(compute_seek_target_100ns(start, end, -1e30), Some(start));
    assert_eq!(compute_seek_target_100ns(start, end, 1e30), Some(end));
}

#[test]
fn seek_target_rejects_non_finite_ratios() {
    let start = secs(10);
    let end = secs(110);
    for ratio in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            compute_seek_target_100ns(start, end, ratio),
            None,
            "ratio={ratio}"
        );
    }
}

#[test]
fn seek_target_rejects_invalid_timelines() {
    assert_eq!(compute_seek_target_100ns(secs(10), secs(10), 0.5), None);
    assert_eq!(compute_seek_target_100ns(secs(20), secs(10), 0.5), None);
    assert_eq!(compute_seek_target_100ns(0, 0, 0.5), None);
    assert_eq!(compute_seek_target_100ns(secs(-30), secs(-5), 0.5), None);
    assert_eq!(compute_seek_target_100ns(secs(-20), 0, 0.5), None);
    // Even extreme ratios must not revive an invalid live timeline.
    assert_eq!(
        compute_seek_target_100ns(secs(10), secs(10), f32::NAN),
        None
    );
}

#[test]
fn media_service_lifecycle_completes_promptly() {
    let (done_tx, done_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let started = Instant::now();
        let service = MediaService::new();
        let _initial = service.poll_tick_state();
        let _snapshot = service.snapshot();
        service.send_command(MediaControlCmd::PlayPause);
        service.send_command(MediaControlCmd::Next);
        service.send_command(MediaControlCmd::Prev);
        service.send_command(MediaControlCmd::SeekRatio(0.5));
        service.send_command(MediaControlCmd::SeekRatio(f32::NAN));
        let _after = service.poll_tick_state();
        let _latest = service.snapshot();
        drop(service);
        let elapsed = started.elapsed();
        let _ = done_tx.send(elapsed);
    });

    let elapsed = done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("MediaService lifecycle must not hang without an active player");
    assert!(
        elapsed < Duration::from_secs(10),
        "MediaService lifecycle took too long: {elapsed:?}"
    );
    handle
        .join()
        .expect("MediaService lifecycle thread panicked");
}
