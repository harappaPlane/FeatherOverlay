pub mod io;
mod poller;
mod state;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use arc_swap::{ArcSwap, Guard};
use domain::AppConfig;

pub use self::io::{
    ConfigLoadError, atomic_write_config, backup_config_path_for, file_mtime, load_config_file,
    retry_io_op,
};
pub use self::state::RuntimeBundle;

use crate::theme_loader::ThemeCatalog;

/// Default background polling interval for `config.toml` hot-reload (`1s` per design doc 7.4).
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Lock-free `config.toml`/`themes.toml` holder with a background polling thread,
/// atomic write-back for `SaveConfigAsync`, and self-reload mtime suppression.
pub struct ConfigWatcher {
    path: PathBuf,
    themes_path: PathBuf,
    store: Arc<ArcSwap<AppConfig>>,
    bundle_store: Arc<ArcSwap<RuntimeBundle>>,
    control: Arc<state::SharedControl>,
    worker: Option<JoinHandle<()>>,
}

impl ConfigWatcher {
    /// Starts watching `path` (and sibling `themes.toml`) with [`DEFAULT_POLL_INTERVAL`].
    #[must_use]
    pub fn start(path: impl Into<PathBuf>) -> Self {
        Self::with_poll_interval(path, DEFAULT_POLL_INTERVAL)
    }

    /// Starts watching `path` with a custom polling interval (useful for fast integration tests).
    #[must_use]
    pub fn with_poll_interval(path: impl Into<PathBuf>, poll_interval: Duration) -> Self {
        let path = path.into();
        let themes_path = sibling_themes_path(&path);
        Self::with_paths(path, themes_path, poll_interval)
    }

    /// Starts watching explicit `config_path` and `themes_path` files.
    #[must_use]
    pub fn with_paths(
        config_path: impl Into<PathBuf>,
        themes_path: impl Into<PathBuf>,
        poll_interval: Duration,
    ) -> Self {
        let path = config_path.into();
        let themes_path = themes_path.into();
        let (initial_cfg, initial_mtime, initial_disk_invalid) = poller::load_or_init(&path);
        let (initial_catalog, initial_themes_mtime) = ThemeCatalog::load_or_init(&themes_path);
        let initial_palette = initial_catalog.resolve(&initial_cfg.ui);
        let initial_bundle = RuntimeBundle {
            config: initial_cfg,
            palette: initial_palette,
            theme_names: initial_catalog.theme_names(),
            theme_generation: 0,
        };
        let store = Arc::new(ArcSwap::from_pointee(initial_cfg));
        let bundle_store = Arc::new(ArcSwap::from_pointee(initial_bundle));
        let control = Arc::new(state::SharedControl {
            state: Mutex::new(state::ControlState {
                stop: false,
                pending_save: None,
            }),
            wake: Condvar::new(),
            catalog: Mutex::new(initial_catalog),
            reload_count: AtomicU64::new(0),
            save_count: AtomicU64::new(0),
            save_seq: AtomicU64::new(0),
            theme_reload_count: AtomicU64::new(0),
        });

        let worker_path = path.clone();
        let worker_themes_path = themes_path.clone();
        let worker_store = Arc::clone(&store);
        let worker_bundle = Arc::clone(&bundle_store);
        let worker_ctrl = Arc::clone(&control);
        let effective_interval = poll_interval.max(Duration::from_millis(10));

        let handle = match thread::Builder::new()
            .name("config-poller".to_owned())
            .spawn(move || {
                poller::poller_loop(
                    &worker_path,
                    &worker_themes_path,
                    &worker_store,
                    &worker_bundle,
                    &worker_ctrl,
                    effective_interval,
                    poller::WatchMtimes {
                        config: initial_mtime,
                        themes: initial_themes_mtime,
                        disk_invalid: initial_disk_invalid,
                    },
                );
            }) {
            Ok(handle) => Some(handle),
            Err(err) => {
                log::error!("[config] config-poller spawn failed ({err}); hot-reload disabled");
                None
            }
        };

        Self {
            path,
            themes_path,
            store,
            bundle_store,
            control,
            worker: handle,
        }
    }

    /// Returns a lock-free guard to the current validated [`AppConfig`] (0 allocations).
    #[must_use]
    pub fn load(&self) -> Guard<Arc<AppConfig>> {
        self.store.load()
    }

    /// Returns a lock-free guard to the resolved [`RuntimeBundle`].
    #[must_use]
    pub fn load_bundle(&self) -> Guard<Arc<RuntimeBundle>> {
        self.bundle_store.load()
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

    /// Returns the watched `themes.toml` path.
    #[must_use]
    pub fn themes_path(&self) -> &Path {
        &self.themes_path
    }

    /// Immediately updates in-memory config and runtime bundle, then schedules
    /// an asynchronous atomic write-back on the background poller thread.
    pub fn request_save(&self, cfg: AppConfig) {
        state::publish_requested_save(cfg, &self.store, &self.bundle_store, &self.control);
    }

    /// Returns the number of successful external config hot-reloads performed so far.
    #[must_use]
    pub fn reload_count(&self) -> u64 {
        self.control.reload_count.load(Ordering::Acquire)
    }

    /// Returns the number of completed atomic write-backs performed so far.
    #[must_use]
    pub fn save_count(&self) -> u64 {
        self.control.save_count.load(Ordering::Acquire)
    }

    /// Returns the number of successful external theme hot-reloads performed so far.
    #[must_use]
    pub fn theme_reload_count(&self) -> u64 {
        self.control.theme_reload_count.load(Ordering::Acquire)
    }
}

fn sibling_themes_path(config_path: &Path) -> PathBuf {
    match config_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("themes.toml"),
        _ => PathBuf::from("themes.toml"),
    }
}

impl Drop for ConfigWatcher {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.control.state.lock() {
            guard.stop = true;
            self.control.wake.notify_all();
        }
        if let Some(handle) = self.worker.take()
            && handle.join().is_err()
        {
            log::warn!("[config] config-poller thread panicked during shutdown");
        }
    }
}
