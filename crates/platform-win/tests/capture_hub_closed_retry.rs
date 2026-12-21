#[path = "common/hub_mock.rs"]
mod hub_mock;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use arc_swap::ArcSwap;
use hub_mock::{HubHarness, MockSession, MockSlot};
use platform_win::PlatformError;

#[test]
fn closed_session_restart_failure_clears_closed_flag_and_allows_clean_retry() {
    let mut t = HubHarness::new();
    let h100 = t.attach(0, 100, 30).unwrap().expect("initial session");
    t.attach(1, 100, 60).unwrap();
    assert_eq!(t.hub.ref_count_for(100), 2);
    assert_eq!(t.hub.effective_fps_for(100), Some(60));

    // Publish an initial frame so the session holds an active display slot before closing.
    h100.store.load().publish(1);
    let _ = t.hub.poll_updates();
    assert!(t.hub.has_active_session_for(100));

    // Simulate WGC GraphicsCaptureItem::Closed followed by a transient start failure.
    h100.closed.store(true, Ordering::Release);
    assert!(t.hub.has_closed_monitor());
    assert_eq!(t.hub.closed_hmonitors()[0], Some(100));

    let failed_restart = t.hub.attach_window_with(0, 100, 30, |_h, _fps, _paused| {
        Err(PlatformError::MonitorLost)
    });
    assert!(matches!(failed_restart, Err(PlatformError::MonitorLost)));

    // Dead session must be retired immediately so has_closed_monitor() drops to false
    // (preventing a 90Hz retry storm) and the old slot is deferred instead of dropped at frame N.
    assert!(
        !t.hub.has_closed_monitor(),
        "failed restart must retire dead session so has_closed_monitor() becomes false"
    );
    assert_eq!(t.hub.active_session_count(), 0);
    assert_eq!(t.hub.ref_count_for(100), 0);
    assert_eq!(t.hub.window_hmonitor(0), None);
    assert_eq!(t.hub.window_hmonitor(1), None);
    assert_eq!(t.sess_drops.load(Ordering::Acquire), 1);
    assert!(t.hub.delayed_release_len() >= 1);

    // Subsequent retry succeeds cleanly and re-establishes the shared session.
    let mut restarted = None;
    let slot_drops = Arc::clone(&t.slot_drops);
    let sess_drops = Arc::clone(&t.sess_drops);
    let ok_restart = t.hub.attach_window_with(0, 100, 30, |_h, fps, paused| {
        let closed = Arc::new(AtomicBool::new(false));
        let store = Arc::new(ArcSwap::from(MockSlot::new(slot_drops)));
        restarted = Some((Arc::clone(&closed), fps, paused, Arc::clone(&store)));
        Ok((
            MockSession {
                closed,
                dropped: sess_drops,
            },
            store,
        ))
    });
    assert!(ok_restart.is_ok());
    assert!(t.hub.has_active_session_for(100));
    assert!(!t.hub.has_closed_monitor());
    assert_eq!(t.hub.ref_count_for(100), 1);
    let (_closed, fps, _paused, store) = restarted.expect("restarted session");
    assert_eq!(fps.load(Ordering::Acquire), 30);

    // Attaching window 1 again shares the recovered session cleanly.
    assert!(t.attach(1, 100, 60).unwrap().is_none());
    assert_eq!(t.hub.ref_count_for(100), 2);
    assert_eq!(fps.load(Ordering::Acquire), 60);

    store.load().publish(2);
    let updates = t.hub.poll_updates();
    let u = updates[0].as_ref().expect("recovered frame");
    assert!(u.includes_window(0) && u.includes_window(1));
    assert_eq!(u.texture.texture_index, 2);
}
