#[path = "common/hub_mock.rs"]
mod hub_mock;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use hub_mock::{HubHarness, MockSlot};

const HMON: isize = 1001;

#[test]
fn zero_start_two_window_share_resize_fps_restore_and_full_release() {
    // 0-window startup: no GPU/WGC work at all.
    let mut t = HubHarness::new();
    assert_eq!(t.hub.active_session_count(), 0);
    assert_eq!(t.hub.delayed_release_len(), 0);
    assert!(t.hub.poll_updates().iter().all(Option::is_none));

    // Window 0 starts the first WGC session at 30 FPS.
    let h0 = t.attach(0, HMON, 30).unwrap().expect("starts session");
    assert_eq!(t.starts.load(Ordering::Acquire), 1);
    assert_eq!(t.hub.active_session_count(), 1);
    assert_eq!(t.hub.effective_fps_for(HMON), Some(30));
    assert_eq!(t.hub.window_fps(0), Some(30));

    // Window 1 joins the same monitor at 90 FPS: share session, sync max FPS.
    assert!(t.attach(1, HMON, 90).unwrap().is_none());
    assert_eq!(t.starts.load(Ordering::Acquire), 1);
    assert_eq!(t.hub.ref_count_for(HMON), 2);
    assert_eq!(t.hub.effective_fps_for(HMON), Some(90));
    assert_eq!(h0.fps.load(Ordering::Acquire), 90);
    assert_eq!(t.hub.window_fps(0), Some(30));
    assert_eq!(t.hub.window_fps(1), Some(90));

    // Single poll produces one shared frame update for both windows.
    h0.store.load().publish(1);
    let updates = t.hub.poll_updates();
    let u = updates[0].as_ref().expect("frame update");
    assert_eq!(h0.store.load().acquire_calls.load(Ordering::Acquire), 1);
    assert!(!u.resized);
    assert!(u.includes_window(0) && u.includes_window(1));
    assert_eq!(u.window_count(), 2);
    drop(updates);

    // Resize at frame 20: synchronous submission + old slot deferred.
    let _ = t.hub.recycle_delayed_releases(20);
    let slot_b = MockSlot::new(Arc::clone(&t.slot_drops));
    slot_b.publish(2);
    h0.store.store(slot_b);
    let updates = t.hub.poll_updates();
    let u = updates[0].as_ref().expect("resize update");
    assert!(u.resized);
    assert!(u.includes_window(0) && u.includes_window(1));
    assert_eq!(u.window_count(), 2);
    assert_eq!(u.texture.texture_index, 2);
    assert_eq!(t.hub.delayed_release_len(), 1);
    assert_eq!(t.slot_drops.load(Ordering::Acquire), 0);
    drop(updates);

    // Old slot survives frames 21 and 22, drops at frame 23 (N+3).
    for f in [21_u64, 22] {
        assert_eq!(t.hub.recycle_delayed_releases(f), 0, "keep at frame {f}");
        assert_eq!(t.slot_drops.load(Ordering::Acquire), 0);
    }
    assert_eq!(t.hub.recycle_delayed_releases(23), 1);
    assert_eq!(t.slot_drops.load(Ordering::Acquire), 1);

    // Detach the 90 FPS window: session stays, 30 FPS automatically restored.
    t.hub.detach_window(1);
    assert_eq!(t.hub.ref_count_for(HMON), 1);
    assert_eq!(t.sess_drops.load(Ordering::Acquire), 0);
    assert_eq!(t.hub.effective_fps_for(HMON), Some(30));
    assert_eq!(h0.fps.load(Ordering::Acquire), 30);
    assert_eq!(t.hub.window_fps(0), Some(30));

    // Detach the last window: WGC session releases immediately, slot deferred.
    t.hub.detach_window(0);
    assert_eq!(t.hub.active_session_count(), 0);
    assert_eq!(t.hub.ref_count_for(HMON), 0);
    assert_eq!(t.sess_drops.load(Ordering::Acquire), 1);
    assert_eq!(t.hub.delayed_release_len(), 1);
    assert_eq!(t.slot_drops.load(Ordering::Acquire), 1);
    // Drop the mock producer handle so its slot_store Arc no longer pins the slot.
    drop(h0);

    // Last slot drops after 3 frames; no pending updates remain.
    assert_eq!(t.hub.recycle_delayed_releases(26), 1);
    assert_eq!(t.hub.delayed_release_len(), 0);
    assert_eq!(t.slot_drops.load(Ordering::Acquire), 2);
    assert!(t.hub.poll_updates().iter().all(Option::is_none));
}
