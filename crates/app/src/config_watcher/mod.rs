pub mod io;
mod poller;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use arc_swap::{ArcSwap, Guard};
use domain::AppConfig;

pub use self::io::{
    ConfigLoadError, atomic_write_config, file_mtime, load_config_file, retry_io_op,
};

/// Default background polling interval for `config.toml` hot-reload (`1s` per design doc 7.4).
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(1);

pub(super) struct ControlState {
    pub(super) stop: bool,
    pub(super) pending_save: Option<AppConfig>,
}

pub(super) struct SharedControl {
    pub(super) state: Mutex<ControlState>,
    pub(super) wake: Condvar,
    pub(super) reload_count: AtomicU64,
    pub(super) save_count: AtomicU64,
}

/// Lock-free `config.toml` holder with a 1-second background polling thread,
/// atomic write-back for `SaveConfigAsync`, and self-reload mtime suppression.
pub struct ConfigWatcher {
    path: PathBuf,
    store: Arc<ArcSwap<AppConfig>>,
    control: Arc<SharedControl>,
    worker: Option<JoinHandle<()>>,
}

impl ConfigWatcher {
    /// Starts watching `path` with [`DEFAULT_POLL_INTERVAL`] (1 second).
    ///
    /// If `path` does not exist yet, attempts to write a default `config.toml`.
    /// If `path` exists but has syntax/validation errors, falls back to [`AppConfig::default`].
    #[must_use]
    pub fn start(path: impl Into<PathBuf>) -> Self {
        Self::with_poll_interval(path, DEFAULT_POLL_INTERVAL)
    }

    /// Starts watching `path` with a custom polling interval (useful for fast integration tests).
    #[must_use]
    pub fn with_poll_interval(path: impl Into<PathBuf>, poll_interval: Duration) -> Self {
        let path = path.into();
        let (initial_cfg, initial_mtime) = poller::load_or_init(&path);
        let store = Arc::new(ArcSwap::from_pointee(initial_cfg));
        let control = Arc::new(SharedControl {
            state: Mutex::new(ControlState {
                stop: false,
                pending_save: None,
            }),
            wake: Condvar::new(),
            reload_count: AtomicU64::new(0),
            save_count: AtomicU64::new(0),
        });

        let worker_path = path.clone();
        let worker_store = Arc::clone(&store);
        let worker_ctrl = Arc::clone(&control);
        let effective_interval = poll_interval.max(Duration::from_millis(10));

        let handle = match thread::Builder::new()
            .name("config-poller".to_owned())
            .spawn(move || {
                poller::poller_loop(
                    &worker_path,
                    &worker_store,
                    &worker_ctrl,
                    effective_interval,
                    initial_mtime,
                );
            }) {
            Ok(handle) => Some(handle),
            Err(err) => {
                eprintln!(
                    "[config] failed to spawn config-poller thread ({err}); hot-reload disabled"
                );
                None
            }
        };

        Self {
            path,
            store,
            control,
            worker: handle,
        }
    }

    /// Returns a lock-free guard to the current validated [`AppConfig`] (0 allocations).
    #[must_use]
    pub fn load(&self) -> Guard<Arc<AppConfig>> {
        self.store.load()
    }

    /// Returns a shared reference to the underlying [`ArcSwap<AppConfig>`].
    #[must_use]
    pub fn store(&self) -> &Arc<ArcSwap<AppConfig>> {
        &self.store
    }

    /// Returns the watched `config.toml` path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Immediately updates the in-memory `ArcSwap<AppConfig>` and schedules an
    /// asynchronous atomic write-back on the background poller thread.
    pub fn request_save(&self, cfg: AppConfig) {
        self.store.store(Arc::new(cfg));
        if let Ok(mut guard) = self.control.state.lock() {
            guard.pending_save = Some(cfg);
            self.control.wake.notify_one();
        }
    }

    /// Returns the number of successful external hot-reloads performed so far.
    #[must_use]
    pub fn reload_count(&self) -> u64 {
        self.control.reload_count.load(Ordering::Acquire)
    }

    /// Returns the number of completed atomic write-backs performed so far.
    #[must_use]
    pub fn save_count(&self) -> u64 {
        self.control.save_count.load(Ordering::Acquire)
    }
}

impl Drop for ConfigWatcher {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.control.state.lock() {
            guard.stop = true;
            self.control.wake.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}
