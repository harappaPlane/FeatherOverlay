use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use arc_swap::ArcSwap;
use platform_win::{CaptureHubCore, HubSession, HubSlot, PlatformResult};

pub struct MockSession {
    pub closed: Arc<AtomicBool>,
    pub dropped: Arc<AtomicUsize>,
}

impl HubSession for MockSession {
    fn is_monitor_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}

impl Drop for MockSession {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
    }
}

pub struct MockSlot {
    pending: AtomicBool,
    next_idx: AtomicUsize,
    pub acquire_calls: AtomicUsize,
    dropped: Arc<AtomicUsize>,
}

impl MockSlot {
    pub fn new(dropped: Arc<AtomicUsize>) -> Arc<Self> {
        Arc::new(Self {
            pending: AtomicBool::new(false),
            next_idx: AtomicUsize::new(0),
            acquire_calls: AtomicUsize::new(0),
            dropped,
        })
    }

    pub fn publish(&self, idx: usize) {
        self.next_idx.store(idx, Ordering::Release);
        self.pending.store(true, Ordering::Release);
    }
}

impl HubSlot for MockSlot {
    fn acquire_display(&self) -> Option<usize> {
        self.acquire_calls.fetch_add(1, Ordering::AcqRel);
        self.pending
            .swap(false, Ordering::AcqRel)
            .then(|| self.next_idx.load(Ordering::Acquire))
    }
}

impl Drop for MockSlot {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::AcqRel);
    }
}

#[allow(dead_code)]
pub struct SessionHandle {
    pub closed: Arc<AtomicBool>,
    pub fps: Arc<AtomicU32>,
    pub paused: Arc<AtomicBool>,
    pub store: Arc<ArcSwap<MockSlot>>,
}

pub struct HubHarness {
    pub hub: CaptureHubCore<MockSession, MockSlot>,
    pub sess_drops: Arc<AtomicUsize>,
    pub slot_drops: Arc<AtomicUsize>,
    pub starts: Arc<AtomicUsize>,
}

impl HubHarness {
    pub fn new() -> Self {
        Self {
            hub: CaptureHubCore::new(),
            sess_drops: Arc::new(AtomicUsize::new(0)),
            slot_drops: Arc::new(AtomicUsize::new(0)),
            starts: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn attach(
        &mut self,
        wid: u8,
        hmon: isize,
        fps: u32,
    ) -> PlatformResult<Option<SessionHandle>> {
        let mut created = None;
        let (sess_d, slot_d, starts) = (
            Arc::clone(&self.sess_drops),
            Arc::clone(&self.slot_drops),
            Arc::clone(&self.starts),
        );
        self.hub
            .attach_window_with(wid, hmon, fps, |_h, target_fps, paused| {
                starts.fetch_add(1, Ordering::AcqRel);
                let closed = Arc::new(AtomicBool::new(false));
                let store = Arc::new(ArcSwap::from(MockSlot::new(slot_d)));
                created = Some(SessionHandle {
                    closed: Arc::clone(&closed),
                    fps: target_fps,
                    paused,
                    store: Arc::clone(&store),
                });
                Ok((
                    MockSession {
                        closed,
                        dropped: sess_d,
                    },
                    store,
                ))
            })?;
        Ok(created)
    }
}
