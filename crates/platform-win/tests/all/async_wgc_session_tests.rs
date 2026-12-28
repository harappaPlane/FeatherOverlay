use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;
use platform_win::{
    AsyncSession, CaptureHubCore, HubSession, HubSlot, PlatformError, SessionStarter,
};

struct DummySession {
    drops: Arc<AtomicUsize>,
}

impl Drop for DummySession {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::AcqRel);
    }
}

struct DummySlot;

impl HubSlot for DummySlot {
    fn acquire_display(&self) -> Option<usize> {
        None
    }
}

#[test]
fn spawn_session_is_non_blocking_and_transitions_to_ready() {
    let starter = SessionStarter::new();
    let closed = Arc::new(AtomicBool::new(false));
    let drops = Arc::new(AtomicUsize::new(0));
    let drops_w = Arc::clone(&drops);

    let t0 = Instant::now();
    let session = starter.spawn_session(closed, move |_cancelled| {
        thread::sleep(Duration::from_millis(50));
        Ok(DummySession { drops: drops_w })
    });
    let spawn_elapsed = t0.elapsed();
    assert!(
        spawn_elapsed < Duration::from_millis(25),
        "spawn_session blocked for {spawn_elapsed:?}"
    );
    assert!(!session.is_monitor_closed());
    assert!(!session.is_start_failed());

    starter.drain_pending();
    assert!(session.is_ready());
    assert!(!session.is_start_failed());
    assert_eq!(drops.load(Ordering::Acquire), 0);

    drop(session);
    assert_eq!(drops.load(Ordering::Acquire), 1);
}

#[test]
fn dropping_async_session_during_startup_drops_built_session_without_leak() {
    let starter = SessionStarter::new();
    let closed = Arc::new(AtomicBool::new(false));
    let drops = Arc::new(AtomicUsize::new(0));
    let drops_w = Arc::clone(&drops);
    let entered = Arc::new(AtomicBool::new(false));
    let entered_w = Arc::clone(&entered);

    let session = starter.spawn_session(closed, move |_cancelled| {
        entered_w.store(true, Ordering::Release);
        thread::sleep(Duration::from_millis(40));
        Ok(DummySession { drops: drops_w })
    });
    while !entered.load(Ordering::Acquire) {
        thread::yield_now();
    }
    let t0 = Instant::now();
    drop(session);
    let drop_elapsed = t0.elapsed();
    assert!(
        drop_elapsed < Duration::from_millis(20),
        "dropping in-flight AsyncSession blocked for {drop_elapsed:?}"
    );

    starter.drain_pending();
    assert_eq!(drops.load(Ordering::Acquire), 1);
}

#[test]
fn failed_async_start_marks_start_failed_without_closed_storm() {
    let starter = SessionStarter::new();
    let closed = Arc::new(AtomicBool::new(false));
    let session = starter
        .spawn_session::<DummySession, _>(closed, |_cancelled| Err(PlatformError::MonitorLost));

    starter.drain_pending();
    assert!(!session.is_ready());
    assert!(!session.is_monitor_closed());
    assert!(session.is_start_failed());
}

#[test]
fn capture_hub_core_retries_start_failed_session_on_reattach() {
    let starter = SessionStarter::new();
    let mut hub: CaptureHubCore<AsyncSession<DummySession>, DummySlot> = CaptureHubCore::new();
    let hmon = 0x1234_isize;

    hub.attach_window_with(0, hmon, 30, |_h, _fps, _paused| {
        let closed = Arc::new(AtomicBool::new(false));
        let session = starter
            .spawn_session::<DummySession, _>(closed, |_cancelled| Err(PlatformError::MonitorLost));
        Ok((session, Arc::new(ArcSwap::from_pointee(DummySlot))))
    })
    .unwrap();
    starter.drain_pending();

    assert!(!hub.has_closed_monitor());
    assert!(!hub.has_active_session_for(hmon));

    let drops = Arc::new(AtomicUsize::new(0));
    let drops_w = Arc::clone(&drops);
    hub.attach_window_with(0, hmon, 60, |_h, _fps, _paused| {
        let closed = Arc::new(AtomicBool::new(false));
        let session = starter.spawn_session(closed, move |_cancelled| {
            Ok(DummySession { drops: drops_w })
        });
        Ok((session, Arc::new(ArcSwap::from_pointee(DummySlot))))
    })
    .unwrap();
    starter.drain_pending();

    assert!(!hub.has_closed_monitor());
    assert!(hub.has_active_session_for(hmon));
    assert_eq!(hub.effective_fps_for(hmon), Some(60));
    drop(hub);
    assert_eq!(drops.load(Ordering::Acquire), 1);
}
