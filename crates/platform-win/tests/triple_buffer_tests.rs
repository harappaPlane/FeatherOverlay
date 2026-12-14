use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use platform_win::{
    DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, TripleBufferState, capture_interval_ns,
    pick_write_index,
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
fn pick_write_index_never_collides_for_all_slot_combinations() {
    for latest in 0..3 {
        for displaying in 0..3 {
            let write = pick_write_index(latest, displaying);
            assert!(write < 3, "write index {write} out of range");
            assert_ne!(
                write, latest,
                "write {write} collided with latest {latest} (displaying={displaying})"
            );
            assert_ne!(
                write, displaying,
                "write {write} collided with displaying {displaying} (latest={latest})"
            );
        }
    }
    // Out-of-range inputs are normalized modulo 3 safely.
    assert!(pick_write_index(5, 7) < 3);
}

#[test]
fn triple_buffer_state_producer_consumer_and_resize_lifecycle() {
    let mut state = TripleBufferState::new(1920, 1080, 60);
    assert_eq!(state.size(), (1920, 1080));
    assert_eq!(state.indices(), (0, 0, false));
    assert_eq!(state.acquire_for_display(), None);

    // Producer writes first frame.
    let w1 = state.next_write_index();
    assert_ne!(w1, 0);
    state.commit_write(w1, 1_000_000);
    assert_eq!(state.indices(), (w1, 0, true));

    // Producer writes again before consumer acquires; must avoid both latest(w1) and displaying(0).
    let w2 = state.next_write_index();
    assert_ne!(w2, w1);
    assert_ne!(w2, 0);
    state.commit_write(w2, 20_000_000);
    assert_eq!(state.indices(), (w2, 0, true));

    // Consumer acquires latest frame.
    assert_eq!(state.acquire_for_display(), Some(w2));
    assert_eq!(state.indices(), (w2, w2, false));
    assert_eq!(state.acquire_for_display(), None);

    // Dynamic resize resets slot indices and updates size.
    assert!(state.needs_resize(2560, 1440));
    assert!(!state.needs_resize(1920, 1080));
    state.apply_resize(2560, 1440);
    assert_eq!(state.size(), (2560, 1440));
    assert_eq!(state.indices(), (0, 0, false));
}

#[test]
fn capture_fps_throttling_intervals_boundaries_and_clamping() {
    assert_eq!(capture_interval_ns(30), 1_000_000_000 / 30);
    assert_eq!(capture_interval_ns(60), 1_000_000_000 / 60);
    assert_eq!(capture_interval_ns(90), 1_000_000_000 / 90);
    // 0 FPS clamps to 1 FPS (1 second interval).
    assert_eq!(capture_interval_ns(0), 1_000_000_000);

    for fps in [30_u32, 60, 90] {
        let interval = capture_interval_ns(fps);
        let mut state = TripleBufferState::new(1280, 720, fps);
        assert!(state.should_capture(0));

        let t0 = 5_000_000_000_u64;
        let w = state.next_write_index();
        state.commit_write(w, t0);

        // Before interval boundary -> throttled.
        assert!(!state.should_capture(t0));
        assert!(!state.should_capture(t0 + interval - 1));
        // Non-monotonic timestamp safely saturates to 0 < interval.
        assert!(!state.should_capture(t0 - 1));
        // Exact boundary and beyond -> allowed.
        assert!(state.should_capture(t0 + interval));
        assert!(state.should_capture(t0 + interval + 1));
    }

    let mut zero_fps = TripleBufferState::new(800, 600, 0);
    assert_eq!(zero_fps.capture_fps(), 1);
    zero_fps.set_capture_fps(0);
    assert_eq!(zero_fps.capture_fps(), 1);
    zero_fps.commit_write(1, 100);
    assert!(!zero_fps.should_capture(100 + 999_999_999));
    assert!(zero_fps.should_capture(100 + 1_000_000_000));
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
