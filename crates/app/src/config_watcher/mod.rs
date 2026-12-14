pub mod io;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use arc_swap::{ArcSwap, Guard};
use domain::AppConfig;

pub use self::io::{ConfigLoadError, atomic_write_config, file_mtime, load_config_file};

/// Default background polling interval for `config.toml` hot-reload (`1s` per design doc 7.4).
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(1);

struct ControlState {
    stop: bool,
    pending_save: Option<AppConfig>,
}

struct SharedControl {
    state: Mutex<ControlState>,
    wake: Condvar,
    reload_count: AtomicU64,
    save_count: AtomicU64,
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
        let (initial_cfg, initial_mtime) = load_or_init(&path);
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

        let handle = thread::Builder::new()
            .name("config-poller".to_owned())
            .spawn(move || {
                poller_loop(
                    &worker_path,
                    &worker_store,
                    &worker_ctrl,
                    effective_interval,
                    initial_mtime,
                );
            })
            .ok();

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

fn load_or_init(path: &Path) -> (AppConfig, Option<SystemTime>) {
    if !path.exists() {
        let default_cfg = AppConfig::default();
        let mtime = atomic_write_config(path, &default_cfg).ok().flatten();
        return (default_cfg, mtime);
    }
    let mtime = file_mtime(path);
    match load_config_file(path) {
        Ok(cfg) => (cfg, mtime),
        Err(err) => {
            eprintln!("[config] initial load failed ({err}); using default config");
            (AppConfig::default(), mtime)
        }
    }
}

fn poller_loop(
    path: &Path,
    store: &ArcSwap<AppConfig>,
    control: &SharedControl,
    poll_interval: Duration,
    mut last_seen_mtime: Option<SystemTime>,
) {
    let mut last_self_written_mtime: Option<SystemTime> = None;

    loop {
        let (pending_save, should_stop) = {
            let Ok(mut guard) = control.state.lock() else {
                break;
            };
            if guard.pending_save.is_none() && !guard.stop {
                let Ok((g, _)) = control.wake.wait_timeout(guard, poll_interval) else {
                    break;
                };
                guard = g;
            }
            (guard.pending_save.take(), guard.stop)
        };

        if let Some(cfg) = pending_save {
            match atomic_write_config(path, &cfg) {
                Ok(written_mtime) => {
                    last_self_written_mtime = written_mtime;
                    last_seen_mtime = written_mtime;
                    control.save_count.fetch_add(1, Ordering::Release);
                }
                Err(err) => {
                    eprintln!("[config] atomic write failed: {err}");
                }
            }
        }

        if should_stop {
            break;
        }

        let current_mtime = file_mtime(path);
        if current_mtime.is_none() || current_mtime == last_seen_mtime {
            continue;
        }
        last_seen_mtime = current_mtime;

        // Self-reload suppression guard: skip re-parsing our own atomic write-back.
        if current_mtime.is_some() && current_mtime == last_self_written_mtime {
            continue;
        }

        match load_config_file(path) {
            Ok(cfg) => {
                store.store(Arc::new(cfg));
                control.reload_count.fetch_add(1, Ordering::Release);
            }
            Err(err) => {
                eprintln!("[config] hot-reload ignored ({err}); keeping previous valid config");
            }
        }
    }
}
