//! PR-A (P0-03, P0-04, P1-01) capture safety tests:
//! - `WgcCapturer` rejects null HMONITOR (0) without creating a broken session.
//! - Display-slot switch delayed release keeps the old slot alive for 3 full ticks
//!   AFTER display switch, even when resize happened >3 ticks earlier (90Hz vs 30fps).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use platform_win::{
    D3dContext, DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, PlatformError, WgcCapturer,
};

struct DropProbe {
    drops: Arc<AtomicUsize>,
}

impl Drop for DropProbe {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn wgc_capturer_rejects_null_hmonitor_and_stays_clean() {
    let d3d = match D3dContext::new() {
        Ok(ctx) => ctx,
        Err(err) => {
            eprintln!("skipping WgcCapturer smoke test (no D3D11 device): {err}");
            return;
        }
    };
    let mut capturer = WgcCapturer::new(d3d, 30);

    assert_eq!(capturer.current_hmonitor(), None);
    let start_err = capturer.start_monitor(0);
    assert!(
        matches!(start_err, Err(PlatformError::InvalidArgument(_))),
        "start_monitor(0) must return InvalidArgument, got {start_err:?}"
    );
    assert_eq!(capturer.current_hmonitor(), None);

    let switch_err = capturer.switch_monitor(0);
    assert!(
        matches!(switch_err, Err(PlatformError::InvalidArgument(_))),
        "switch_monitor(0) must return InvalidArgument, got {switch_err:?}"
    );
    assert_eq!(capturer.current_hmonitor(), None);

    // Stopping an idle capturer and recycling frames must be safe no-ops.
    capturer.stop();
    assert_eq!(capturer.recycle_delayed_releases(1), 0);
    assert!(capturer.try_acquire_latest_texture().is_none());
}

#[test]
fn delayed_release_from_display_switch_prevents_zero_frame_drop_after_slow_resize() {
    assert_eq!(DEFAULT_DELAY_FRAMES, 3);

    // Simulate 90Hz main loop + 30fps WGC resize:
    // - Tick 10: WGC resizes and creates NEW_SLOT, while OpenVR is STILL displaying OLD_SLOT.
    // - Ticks 11..=16 (>3 ticks): NEW_SLOT has not produced a frame yet; OLD_SLOT stays displayed.
    // - Tick 17: NEW_SLOT produces its first frame, main thread switches display slot to NEW_SLOT
    //   and pushes OLD_SLOT into DelayedReleaseQueue at frame_index = 17.
    let mut queue = DelayedReleaseQueue::new(DEFAULT_DELAY_FRAMES);
    let drops = Arc::new(AtomicUsize::new(0));
    let old_slot = Arc::new(DropProbe {
        drops: Arc::clone(&drops),
    });

    // Main thread keeps `active_display_slot = Some(old_slot)` during ticks 10..=16.
    let mut active_display_slot = Some(old_slot);
    for tick in 10..=16_u64 {
        assert_eq!(queue.recycle(tick), 0);
        assert_eq!(drops.load(Ordering::SeqCst), 0);
    }

    // Tick 17: display slot switches -> retire old_slot with frame_index = 17.
    if let Some(prev) = active_display_slot.take() {
        queue.push(17, prev);
    }

    // Must NOT drop on ticks 17, 18, 19 (0, 1, 2 frames after switch).
    for tick in [17_u64, 18, 19] {
        assert_eq!(
            queue.recycle(tick),
            0,
            "OLD_SLOT must remain alive at tick {tick} (<3 frames after display switch)"
        );
        assert_eq!(drops.load(Ordering::SeqCst), 0);
    }

    // Tick 20 (exactly 3 frames after display switch): OLD_SLOT is safely dropped.
    assert_eq!(queue.recycle(20), 1);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert!(queue.is_empty());
}
