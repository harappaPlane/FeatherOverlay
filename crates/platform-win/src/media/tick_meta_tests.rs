use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use domain::MediaTickState;

use super::*;

const SEC_100NS: i64 = 10_000_000;

fn values(
    has_session: bool,
    is_playing: bool,
    can_seek: bool,
    start_100ns: i64,
    end_100ns: i64,
    pos_100ns: i64,
) -> MediaTickValues {
    MediaTickValues {
        has_session,
        is_playing,
        can_seek,
        start_100ns,
        end_100ns,
        pos_100ns,
    }
}

fn expected_state(
    generation: u64,
    has_session: bool,
    is_playing: bool,
    can_seek: bool,
    position_secs: u32,
    duration_secs: u32,
) -> MediaTickState {
    MediaTickState {
        generation,
        has_session,
        is_playing,
        can_seek,
        position_secs,
        duration_secs,
    }
}

#[test]
fn default_state_matches_default() {
    let meta = MediaTickMeta::new();
    assert_eq!(meta.poll(), MediaTickState::default());
}

#[test]
fn publish_poll_round_trip_flags_and_fields() {
    let meta = MediaTickMeta::new();
    meta.publish(
        7,
        values(true, false, false, 0, 120 * SEC_100NS, 30 * SEC_100NS),
    );
    let state = meta.poll();
    assert_eq!(state, expected_state(7, true, false, false, 30, 120));

    meta.publish(8, values(true, true, true, 0, 0, 0));
    let state = meta.poll();
    assert_eq!(state, expected_state(8, true, true, false, 0, 0));

    meta.publish(
        9,
        values(true, false, true, 0, 120 * SEC_100NS, 30 * SEC_100NS),
    );
    let state = meta.poll();
    assert_eq!(state, expected_state(9, true, false, true, 30, 120));

    meta.publish(
        42,
        values(false, true, true, 0, 120 * SEC_100NS, 30 * SEC_100NS),
    );
    let state = meta.poll();
    assert_eq!(state, expected_state(42, false, false, false, 0, 0));
}

#[test]
fn playback_interpolation_advances_position() {
    let meta = MediaTickMeta::new();
    meta.publish(1, values(true, true, true, 0, 120 * SEC_100NS, 99_500_000));
    thread::sleep(Duration::from_millis(80));
    let state = meta.poll();
    assert_eq!(state.position_secs, 10);
}

#[test]
fn poll_waits_out_odd_seq_contention() {
    let meta = Arc::new(MediaTickMeta::new());
    meta.seq.store(1, Ordering::Release);
    let writer_meta = Arc::clone(&meta);
    let writer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(15));
        writer_meta.generation.store(99, Ordering::Relaxed);
        writer_meta
            .flags
            .store(FLAG_HAS_SESSION | FLAG_CAN_SEEK, Ordering::Relaxed);
        writer_meta.start_100ns.store(0, Ordering::Relaxed);
        writer_meta
            .end_100ns
            .store(60 * SEC_100NS, Ordering::Relaxed);
        writer_meta
            .pos_100ns
            .store(15 * SEC_100NS, Ordering::Relaxed);
        writer_meta
            .updated_ms
            .store(writer_meta.now_ms(), Ordering::Relaxed);
        writer_meta.seq.store(2, Ordering::Release);
    });
    let state = meta.poll();
    writer.join().expect("writer thread panicked");
    assert_eq!(state.generation, 99);
    assert!(state.has_session);
    assert!(!state.is_playing);
    assert!(state.can_seek);
    assert_eq!(state.position_secs, 15);
    assert_eq!(state.duration_secs, 60);
}

#[test]
fn compute_timeline_state_rejects_invalid_ranges() {
    let compute = super::super::compute_timeline_state;
    assert_eq!(compute(10, 10, 5, true, 0.0), (false, 0, 0));
    assert_eq!(compute(10, 5, 5, true, 0.0), (false, 0, 0));
    assert_eq!(compute(-5, 0, -5, false, 0.0), (false, 0, 0));
}

#[test]
fn compute_timeline_state_handles_elapsed_edge_cases() {
    let compute = super::super::compute_timeline_state;
    let end = 120 * SEC_100NS;
    let pos = 30 * SEC_100NS;
    for playing in [false, true] {
        assert_eq!(compute(0, end, pos, playing, 0.0), (true, 30, 120));
        assert_eq!(compute(0, end, pos, playing, f64::NAN), (true, 30, 120));
        assert_eq!(compute(0, end, pos, playing, -5.0), (true, 30, 120));
        assert_eq!(
            compute(0, end, pos, playing, f64::INFINITY),
            (true, 30, 120)
        );
    }
}

#[test]
fn compute_timeline_state_clamps_position() {
    let compute = super::super::compute_timeline_state;
    let end = 120 * SEC_100NS;
    assert_eq!(compute(0, end, -10 * SEC_100NS, false, 0.0), (true, 0, 120));
    assert_eq!(compute(0, end, 0, false, 0.0), (true, 0, 120));
    assert_eq!(compute(0, end, end, false, 0.0), (true, 120, 120));
    assert_eq!(
        compute(0, end, end + 10 * SEC_100NS, false, 0.0),
        (true, 120, 120)
    );
}

#[test]
fn compute_timeline_state_advances_only_when_playing() {
    let compute = super::super::compute_timeline_state;
    let end = 120 * SEC_100NS;
    let pos = 30 * SEC_100NS;
    assert_eq!(compute(0, end, pos, true, 2.0), (true, 32, 120));
    assert_eq!(compute(0, end, pos, false, 2.0), (true, 30, 120));
}
