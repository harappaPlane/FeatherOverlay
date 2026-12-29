use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use arc_swap::ArcSwap;

mod extract;
mod filter;
mod reconcile;
mod worker;

pub use extract::split_toast_texts;
pub use filter::is_app_blocked;
pub use reconcile::NotificationTracker;

/// Target edge length (pixels) of decoded notification icons.
pub const NOTIFICATION_ICON_SIZE: u32 = 48;

/// Extracted Windows toast notification shown on the wrist overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationPayload {
    pub os_id: u32,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub icon_rgba_pm: Option<Vec<u8>>,
}

/// Active notifications keyed by OS listener id.
pub type NotificationPayloadMap = BTreeMap<u32, Arc<NotificationPayload>>;

/// Notification lifecycle delta emitted by the listener worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationEvent {
    Added(u32),
    Removed(u32),
}

#[derive(Debug)]
pub(crate) struct FilterState {
    pub(crate) enabled: bool,
    pub(crate) blocked_apps: Arc<[String]>,
}

pub(crate) enum WorkerCommand {
    Dismiss(u32),
}

/// Background Windows `UserNotificationListener` service.
pub struct NotificationService {
    events_rx: Receiver<NotificationEvent>,
    payloads: Arc<ArcSwap<NotificationPayloadMap>>,
    filter: Arc<ArcSwap<FilterState>>,
    cmd_tx: Option<Sender<WorkerCommand>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl NotificationService {
    /// Creates the service and spawns the dedicated `feather-notify` worker thread.
    #[must_use]
    pub fn new() -> Self {
        let payloads = Arc::new(ArcSwap::from_pointee(NotificationPayloadMap::new()));
        let filter = Arc::new(ArcSwap::from_pointee(FilterState {
            enabled: true,
            blocked_apps: Arc::from(Vec::<String>::new()),
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (events_tx, events_rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let worker_payloads = Arc::clone(&payloads);
        let worker_filter = Arc::clone(&filter);
        let worker_stop = Arc::clone(&stop);
        let spawned = thread::Builder::new()
            .name("feather-notify".to_owned())
            .spawn(move || {
                worker::run_worker(
                    worker_payloads,
                    worker_filter,
                    events_tx,
                    cmd_rx,
                    worker_stop,
                );
            });
        match spawned {
            Ok(worker) => Self {
                events_rx,
                payloads,
                filter,
                cmd_tx: Some(cmd_tx),
                stop,
                worker: Some(worker),
            },
            Err(err) => {
                log::error!("[notify] failed to spawn feather-notify worker thread: {err}");
                Self {
                    events_rx,
                    payloads,
                    filter,
                    cmd_tx: None,
                    stop,
                    worker: None,
                }
            }
        }
    }

    /// Replaces the atomic filter used when deciding whether new notifications surface.
    pub fn set_filter(&self, enabled: bool, blocked_apps: Arc<[String]>) {
        self.filter.store(Arc::new(FilterState {
            enabled,
            blocked_apps,
        }));
    }

    /// Drains pending lifecycle events without blocking or allocating.
    pub fn drain_events(&self, out: &mut [Option<NotificationEvent>]) -> usize {
        let mut count = 0;
        while count < out.len() {
            match self.events_rx.try_recv() {
                Ok(event) => {
                    out[count] = Some(event);
                    count += 1;
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        count
    }

    /// Loads the latest notification payload map without locking.
    #[must_use]
    pub fn payload_snapshot(&self) -> Arc<NotificationPayloadMap> {
        self.payloads.load_full()
    }

    /// Queues dismissal of an OS notification by listener id.
    pub fn dismiss(&self, os_id: u32) {
        if let Some(tx) = &self.cmd_tx
            && tx.send(WorkerCommand::Dismiss(os_id)).is_err()
        {
            self.stop.store(true, Ordering::Release);
        }
    }
}

impl Default for NotificationService {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for NotificationService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.cmd_tx = None;
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            log::error!("[notify] feather-notify worker thread panicked");
        }
    }
}
