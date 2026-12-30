use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use platform_win::{
    TripleBufferConsumer, TripleBufferProducer, capture_interval_ns, is_frame_throttled,
    should_skip_frame, split_triple_buffer_core,
};

#[test]
fn split_triple_buffer_core_commit_and_acquire_roundtrip() {
    let (mut producer, mut consumer): (TripleBufferProducer, TripleBufferConsumer) =
        split_triple_buffer_core();
    assert_eq!(consumer.acquire_display(), None);

    let written = producer.commit_write();
    assert!(written < 3, "written index {written} out of range");
    assert_eq!(consumer.acquire_display(), Some(written));
    assert_eq!(consumer.displaying_index(), written);
    assert_eq!(consumer.acquire_display(), None);
    assert_eq!(consumer.displaying_index(), written);

    let next = producer.commit_write();
    assert!(next < 3, "next written index {next} out of range");
    assert_ne!(next, written);
    assert_eq!(consumer.acquire_display(), Some(next));
    assert_eq!(consumer.displaying_index(), next);
    assert_eq!(consumer.acquire_display(), None);
}

#[test]
fn split_triple_buffer_core_is_send_spsc_across_threads_for_5000_writes() {
    const WRITES: usize = 5_000;
    let (mut producer, mut consumer): (TripleBufferProducer, TripleBufferConsumer) =
        split_triple_buffer_core();
    let consumed = Arc::new(AtomicUsize::new(0));
    let consumed_for_producer = Arc::clone(&consumed);

    let producer_thread = thread::spawn(move || {
        for i in 0..WRITES {
            let written = producer.commit_write();
            assert!(
                written < 3,
                "write {i} produced out-of-range index {written}"
            );
            while consumed_for_producer.load(Ordering::Acquire) <= i {
                thread::yield_now();
            }
        }
    });

    let mut acquired = 0usize;
    while acquired < WRITES {
        if let Some(idx) = consumer.acquire_display() {
            assert!(
                idx < 3,
                "acquired index {idx} out of range at write {acquired}"
            );
            assert_eq!(consumer.displaying_index(), idx);
            acquired += 1;
            consumed.store(acquired, Ordering::Release);
        } else {
            thread::yield_now();
        }
    }

    producer_thread
        .join()
        .expect("producer thread must complete without panicking");
    assert_eq!(acquired, WRITES);
    assert_eq!(consumer.acquire_display(), None);
}

#[test]
fn should_skip_frame_skips_while_paused_and_matches_throttle_when_active() {
    // Paused skips unconditionally, including before any frame was ever copied.
    assert!(should_skip_frame(true, None, 0, 30));
    assert!(should_skip_frame(true, Some(0), 1_000_000_000, 30));
    assert!(should_skip_frame(true, Some(123), 0, 0));

    let fps = 30;
    let interval = capture_interval_ns(fps);
    // Explicit contract checks independent of is_frame_throttled.
    assert!(!should_skip_frame(false, None, 0, fps));
    assert!(should_skip_frame(
        false,
        Some(1_000_000_000),
        1_000_000_000 + interval - 1,
        fps
    ));
    assert!(!should_skip_frame(
        false,
        Some(1_000_000_000),
        1_000_000_000 + interval,
        fps
    ));
    assert!(!should_skip_frame(
        false,
        Some(1_000_000_000),
        1_000_000_000 + interval + 1,
        fps
    ));

    // Active path must match is_frame_throttled across boundaries and non-monotonic time.
    let cases = [
        (None, 0_u64),
        (Some(1_000_000_000), 1_000_000_000),
        (Some(1_000_000_000), 1_000_000_000 + interval - 1),
        (Some(1_000_000_000), 1_000_000_000 - 1),
        (Some(1_000_000_000), 1_000_000_000 + interval),
        (Some(1_000_000_000), 1_000_000_000 + interval + 1),
    ];
    for (last, now) in cases {
        let expected = is_frame_throttled(last, now, fps);
        assert_eq!(
            should_skip_frame(false, last, now, fps),
            expected,
            "last={last:?} now={now} fps={fps}"
        );
    }
}

#[test]
fn should_skip_frame_keeps_30fps_cadence_under_90hz_frame_arrivals() {
    let tick_ns = 1_000_000_000_u64 / 90;
    let mut last_copy = None;
    let mut copied = 0usize;
    for tick in 0..90_u64 {
        let now = tick * tick_ns;
        if !should_skip_frame(false, last_copy, now, 30) {
            last_copy = Some(now);
            copied += 1;
        }
    }
    assert_eq!(copied, 30, "30fps capture must accept 30 of 90 arrivals");

    // Pausing mid-stream skips every remaining 90Hz arrival without advancing the timer.
    let saved_last = last_copy;
    let mut paused_copies = 0usize;
    for tick in 90..180_u64 {
        let now = tick * tick_ns;
        if !should_skip_frame(true, last_copy, now, 30) {
            last_copy = Some(now);
            paused_copies += 1;
        }
    }
    assert_eq!(paused_copies, 0);
    assert_eq!(last_copy, saved_last);
}
