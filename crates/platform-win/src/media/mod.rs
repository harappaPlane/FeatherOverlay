use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use arc_swap::ArcSwap;
use domain::{MediaControlCmd, MediaTickState};

mod gsmtc;
mod session_track;
mod session_update;
mod thumbnail;
mod tick_meta;
mod worker;

use tick_meta::MediaTickMeta;

/// Target edge length (pixels) of the decoded media artwork texture.
pub const MEDIA_ARTWORK_SIZE: u32 = 60;

/// Full media display state shared with the UI thread through an `ArcSwap`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaDisplaySnapshot {
    pub generation: u64,
    pub has_session: bool,
    pub is_playing: bool,
    pub can_seek: bool,
    pub position_secs: u32,
    pub duration_secs: u32,
    pub title: String,
    pub artist: String,
    pub artwork_rgba_pm: Option<Vec<u8>>,
}

/// Computes `(can_seek, position_secs, duration_secs)` from GSMTC timeline values.
///
/// All inputs are 100ns ticks; `position` is interpolated forward when playing and
/// clamped defensively against invalid live-stream timelines and non-finite floats.
#[must_use]
pub fn compute_timeline_state(
    start_100ns: i64,
    end_100ns: i64,
    pos_100ns: i64,
    is_playing: bool,
    elapsed_since_update_secs: f64,
) -> (bool, u32, u32) {
    if end_100ns <= start_100ns || end_100ns <= 0 {
        return (false, 0, 0);
    }
    let elapsed = if elapsed_since_update_secs.is_finite() && elapsed_since_update_secs > 0.0 {
        elapsed_since_update_secs
    } else {
        0.0
    };
    let span_100ns = (end_100ns as f64) - (start_100ns as f64);
    let mut position_100ns = pos_100ns as f64 - start_100ns as f64;
    if is_playing {
        let delta = elapsed * 10_000_000.0;
        if delta.is_finite() && delta > 0.0 {
            position_100ns += delta;
        }
    }
    if !position_100ns.is_finite() || position_100ns < 0.0 {
        position_100ns = 0.0;
    } else if position_100ns > span_100ns {
        position_100ns = span_100ns;
    }
    let duration_secs = (span_100ns / 10_000_000.0).clamp(0.0, u32::MAX as f64) as u32;
    let position_secs = (position_100ns / 10_000_000.0).clamp(0.0, duration_secs as f64) as u32;
    (true, position_secs, duration_secs)
}

/// Maps a normalized `ratio` onto the session's `[start_100ns, end_100ns]` range.
///
/// Returns `None` for invalid live timelines or non-finite ratios.
#[must_use]
pub fn compute_seek_target_100ns(start_100ns: i64, end_100ns: i64, ratio: f32) -> Option<i64> {
    if end_100ns <= start_100ns || end_100ns <= 0 || !ratio.is_finite() {
        return None;
    }
    let clamped = f64::from(ratio.clamp(0.0, 1.0));
    let span = (end_100ns as f64) - (start_100ns as f64);
    let offset = (span * clamped).round();
    let target = start_100ns as f64 + offset;
    if !target.is_finite() {
        return None;
    }
    Some(target.clamp(start_100ns as f64, end_100ns as f64) as i64)
}

/// Background GSMTC/WIC media poller with a lock-free tick state and snapshot.
pub struct MediaService {
    snapshot: Arc<ArcSwap<MediaDisplaySnapshot>>,
    meta: Arc<MediaTickMeta>,
    cmd_tx: Option<Sender<MediaControlCmd>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl MediaService {
    /// Creates the service and spawns the dedicated `feather-media` worker thread.
    #[must_use]
    pub fn new() -> Self {
        let snapshot = Arc::new(ArcSwap::from_pointee(MediaDisplaySnapshot::default()));
        let meta = Arc::new(MediaTickMeta::new());
        let stop = Arc::new(AtomicBool::new(false));
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let worker_snapshot = Arc::clone(&snapshot);
        let worker_meta = Arc::clone(&meta);
        let worker_stop = Arc::clone(&stop);
        let spawned = thread::Builder::new()
            .name("feather-media".to_owned())
            .spawn(move || worker::run_worker(worker_snapshot, worker_meta, cmd_rx, worker_stop));
        match spawned {
            Ok(worker) => Self {
                snapshot,
                meta,
                cmd_tx: Some(cmd_tx),
                stop,
                worker: Some(worker),
            },
            Err(err) => {
                log::error!("[media] failed to spawn feather-media worker thread: {err}");
                Self {
                    snapshot,
                    meta,
                    cmd_tx: None,
                    stop,
                    worker: None,
                }
            }
        }
    }

    /// Reads the allocation-free per-tick media progress state.
    #[must_use]
    pub fn poll_tick_state(&self) -> MediaTickState {
        self.meta.poll()
    }

    /// Loads the latest full display snapshot for UI-thread consumption.
    #[must_use]
    pub fn snapshot(&self) -> Arc<MediaDisplaySnapshot> {
        self.snapshot.load_full()
    }

    /// Queues a transport command for asynchronous execution on the worker thread.
    pub fn send_command(&self, cmd: MediaControlCmd) {
        if let Some(tx) = &self.cmd_tx
            && tx.send(cmd).is_err()
        {
            self.stop.store(true, std::sync::atomic::Ordering::Release);
        }
    }
}

impl Default for MediaService {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MediaService {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        self.cmd_tx = None;
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            log::error!("[media] feather-media worker thread panicked");
        }
    }
}
