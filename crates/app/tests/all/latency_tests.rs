use std::time::Duration;

use app::{LATENCY_RING_CAPACITY, LatencyTracker};

#[test]
fn empty_and_single_sample_tracker() {
    let mut tracker = LatencyTracker::new();
    assert!(tracker.is_empty());
    assert_eq!(tracker.len(), 0);
    assert_eq!(tracker.total_recorded(), 0);
    assert!(tracker.summary().is_none());

    tracker.record(Duration::from_micros(250));
    assert!(!tracker.is_empty());
    assert_eq!(tracker.len(), 1);
    assert_eq!(tracker.total_recorded(), 1);

    let s = tracker.summary().expect("single sample summary");
    assert_eq!(s.sample_count, 1);
    assert!((s.p50_us - 250.0).abs() < 1e-9);
    assert!((s.p95_us - 250.0).abs() < 1e-9);
    assert!((s.p99_us - 250.0).abs() < 1e-9);
    assert!((s.max_us - 250.0).abs() < 1e-9);
}

#[test]
fn percentile_accuracy_for_100_samples() {
    let mut tracker = LatencyTracker::new();
    // Insert in reverse order to ensure sorting inside `summary()` is verified.
    for us in (1..=100).rev() {
        tracker.record_nanos(us * 1_000);
    }

    let s = tracker.summary().expect("100-sample summary");
    assert_eq!(s.sample_count, 100);
    assert!((s.p50_us - 50.0).abs() < 1e-9);
    assert!((s.p95_us - 95.0).abs() < 1e-9);
    assert!((s.p99_us - 99.0).abs() < 1e-9);
    assert!((s.max_us - 100.0).abs() < 1e-9);
}

#[test]
fn ring_buffer_overwrites_oldest_samples_beyond_1024() {
    let mut tracker = LatencyTracker::new();

    // First 1,024 samples are huge (9000 us).
    for _ in 0..LATENCY_RING_CAPACITY {
        tracker.record_nanos(9_000_000);
    }
    assert_eq!(tracker.len(), LATENCY_RING_CAPACITY);
    assert_eq!(tracker.total_recorded(), LATENCY_RING_CAPACITY as u64);

    // Overwrite all 1,024 slots with 1..=1024 us.
    for us in 1..=(LATENCY_RING_CAPACITY as u64) {
        tracker.record_nanos(us * 1_000);
    }

    assert_eq!(tracker.len(), LATENCY_RING_CAPACITY);
    assert_eq!(tracker.total_recorded(), (LATENCY_RING_CAPACITY * 2) as u64);

    let s = tracker.summary().expect("wrapped summary");
    assert_eq!(s.sample_count, 1024);
    // Nearest-rank on 1..=1024:
    // P50: ceil(1024 * 50 / 100) = 512 -> 512 us
    // P95: ceil(1024 * 95 / 100) = 973 -> 973 us
    // P99: ceil(1024 * 99 / 100) = 1014 -> 1014 us
    assert!((s.p50_us - 512.0).abs() < 1e-9);
    assert!((s.p95_us - 973.0).abs() < 1e-9);
    assert!((s.p99_us - 1014.0).abs() < 1e-9);
    assert!((s.max_us - 1024.0).abs() < 1e-9);

    tracker.reset();
    assert!(tracker.is_empty());
    assert_eq!(tracker.total_recorded(), 0);
    assert!(tracker.summary().is_none());
}
