use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use platform_win::{
    DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, capture_interval_ns, is_frame_throttled,
};

struct DropCounter {
    count: Arc<AtomicUsize>,
}

impl Drop for DropCounter {
    fn drop(&mut self) {
        self.count.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn capture_fps_throttling_intervals_boundaries_and_clamping() {
    assert_eq!(capture_interval_ns(1), 1_000_000_000);
    assert_eq!(capture_interval_ns(30), 1_000_000_000 / 30);
    assert_eq!(capture_interval_ns(60), 1_000_000_000 / 60);
    assert_eq!(capture_interval_ns(90), 1_000_000_000 / 90);
    assert_eq!(capture_interval_ns(120), 1_000_000_000 / 120);
    // 0 FPS clamps to 1 FPS (1 second interval).
    assert_eq!(capture_interval_ns(0), 1_000_000_000);
    assert_eq!(capture_interval_ns(0), capture_interval_ns(1));

    // Higher capture FPS yields a strictly shorter interval.
    let intervals: Vec<u64> = [30_u32, 60, 90]
        .into_iter()
        .map(capture_interval_ns)
        .collect();
    for pair in intervals.windows(2) {
        assert!(pair[0] > pair[1], "intervals must decrease: {intervals:?}");
    }

    // Exact boundary: throttled one ns before interval and on non-monotonic timestamp, allowed at interval.
    for fps in [30_u32, 60, 90] {
        let interval = capture_interval_ns(fps);
        let last_capture = 5_000_000_000_u64;
        assert!(!is_frame_throttled(None, last_capture, fps));
        assert!(is_frame_throttled(
            Some(last_capture),
            last_capture - 1,
            fps
        ));
        assert!(is_frame_throttled(
            Some(last_capture),
            last_capture + interval - 1,
            fps
        ));
        assert!(!is_frame_throttled(
            Some(last_capture),
            last_capture + interval,
            fps
        ));
    }
}

#[test]
fn delayed_release_queue_retains_for_three_frames_and_drops_after() {
    assert_eq!(DEFAULT_DELAY_FRAMES, 3);

    let mut queue = DelayedReleaseQueue::default();
    assert_eq!(queue.delay_frames(), 3);
    assert!(queue.is_empty());

    let shared = Arc::new(42_u32);
    let dropped_count = Arc::new(AtomicUsize::new(0));
    let item = (
        Arc::clone(&shared),
        DropCounter {
            count: Arc::clone(&dropped_count),
        },
    );

    queue.push(10, item);
    assert_eq!(queue.len(), 1);
    assert_eq!(Arc::strong_count(&shared), 2);

    // Frames 10, 11, 12 (< 3 frames elapsed) must NOT drop.
    assert_eq!(queue.recycle(10), 0);
    assert_eq!(queue.recycle(11), 0);
    assert_eq!(queue.recycle(12), 0);
    assert_eq!(dropped_count.load(Ordering::SeqCst), 0);
    assert_eq!(Arc::strong_count(&shared), 2);

    // Frame 13 (3 frames elapsed) MUST drop.
    assert_eq!(queue.recycle(13), 1);
    assert!(queue.is_empty());
    assert_eq!(dropped_count.load(Ordering::SeqCst), 1);
    assert_eq!(Arc::strong_count(&shared), 1);
}

#[test]
fn delayed_release_queue_orders_multiple_items_and_drain_all() {
    let mut queue = DelayedReleaseQueue::new(DEFAULT_DELAY_FRAMES);
    let c1 = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::new(AtomicUsize::new(0));

    queue.push(
        5,
        DropCounter {
            count: Arc::clone(&c1),
        },
    );
    queue.push(
        7,
        DropCounter {
            count: Arc::clone(&c2),
        },
    );

    assert_eq!(queue.recycle(7), 0);
    assert_eq!(queue.recycle(8), 1);
    assert_eq!(c1.load(Ordering::SeqCst), 1);
    assert_eq!(c2.load(Ordering::SeqCst), 0);
    assert_eq!(queue.len(), 1);

    assert_eq!(queue.drain_all(), 1);
    assert_eq!(c2.load(Ordering::SeqCst), 1);
    assert!(queue.is_empty());
}
