#[path = "common/hub_mock.rs"]
mod hub_mock;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use hub_mock::{HubHarness, MockSlot};
use platform_win::{MAX_HUB_WINDOWS, PlatformError};

#[test]
fn single_consumer_sync_submit_refcount_max_fps_and_zero_ref_auto_release() {
    let mut t = HubHarness::new();
    for bad in [MAX_HUB_WINDOWS as u8, 9, 255] {
        assert!(matches!(
            t.attach(bad, 100, 30),
            Err(PlatformError::InvalidArgument(_))
        ));
    }
    assert!(matches!(
        t.attach(0, 0, 30),
        Err(PlatformError::InvalidArgument(_))
    ));

    let h100 = t.attach(0, 100, 30).unwrap().expect("starts session");
    assert!(t.attach(2, 100, 90).unwrap().is_none());
    assert!(t.attach(5, 100, 60).unwrap().is_none());
    assert_eq!(t.starts.load(Ordering::Acquire), 1);
    assert_eq!(t.hub.active_session_count(), 1);
    assert_eq!(t.hub.ref_count_for(100), 3);
    assert_eq!(t.hub.effective_fps_for(100), Some(90));
    assert_eq!(h100.fps.load(Ordering::Acquire), 90);

    // 1 poll_updates calls acquire_display at most once and notifies all 3 windows.
    h100.store.load().publish(1);
    let updates = t.hub.poll_updates();
    let u = updates[0].as_ref().expect("frame update");
    assert_eq!(u.hmonitor, 100);
    assert!(!u.resized);
    assert_eq!(u.texture.texture_index, 1);
    assert_eq!(u.window_count(), 3);
    assert!(u.includes_window(0) && u.includes_window(2) && u.includes_window(5));
    assert!(!u.includes_window(1));
    assert_eq!(h100.store.load().acquire_calls.load(Ordering::Acquire), 1);

    assert_eq!(t.hub.latest_slot_for_window(5).unwrap().texture_index, 1);
    assert_eq!(h100.store.load().acquire_calls.load(Ordering::Acquire), 1);

    // Detaching win2 restores 60fps; lowering win5 restores 30fps; 0 refs drops session.
    t.hub.detach_window(2);
    assert_eq!(t.hub.effective_fps_for(100), Some(60));
    assert_eq!(h100.fps.load(Ordering::Acquire), 60);
    t.hub.set_window_fps(5, 30);
    assert_eq!(t.hub.effective_fps_for(100), Some(30));
    assert_eq!(h100.fps.load(Ordering::Acquire), 30);

    t.hub.detach_window(5);
    t.hub.detach_window(0);
    assert_eq!(t.hub.active_session_count(), 0);
    assert_eq!(t.hub.ref_count_for(100), 0);
    assert_eq!(t.sess_drops.load(Ordering::Acquire), 1);
    assert!(t.hub.delayed_release_len() >= 1);
}

#[test]
fn resize_notifies_all_shared_windows_and_delays_old_slot_drop_by_three_frames() {
    let mut t = HubHarness::new();
    let h200 = t.attach(0, 200, 30).unwrap().expect("session 200");
    t.attach(3, 200, 60).unwrap();

    h200.store.load().publish(0);
    let _ = t.hub.poll_updates();
    let _ = t.hub.recycle_delayed_releases(10);

    let slot_b = MockSlot::new(Arc::clone(&t.slot_drops));
    slot_b.publish(2);
    h200.store.store(slot_b);

    let updates = t.hub.poll_updates();
    let u = updates[0].as_ref().expect("resize update");
    assert!(u.resized && u.includes_window(0) && u.includes_window(3));
    assert_eq!(u.texture.texture_index, 2);
    assert_eq!(t.hub.delayed_release_len(), 1);
    assert_eq!(t.slot_drops.load(Ordering::Acquire), 0);

    for f in [10_u64, 11, 12] {
        assert_eq!(t.hub.recycle_delayed_releases(f), 0, "keep at frame {f}");
        assert_eq!(t.slot_drops.load(Ordering::Acquire), 0);
    }
    assert_eq!(
        t.hub.recycle_delayed_releases(13),
        1,
        "release at frame N+3"
    );
    assert_eq!(t.slot_drops.load(Ordering::Acquire), 1);

    t.hub.set_all_paused(true);
    assert!(h200.paused.load(Ordering::Acquire));
    assert!(!t.hub.has_closed_monitor());
    h200.closed.store(true, Ordering::Release);
    assert!(t.hub.has_closed_monitor());
    assert_eq!(t.hub.closed_hmonitors()[0], Some(200));
}
