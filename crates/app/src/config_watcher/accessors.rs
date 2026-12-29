use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use arc_swap::{ArcSwap, Guard};
use domain::AppConfig;

use super::ConfigWatcher;
use super::RuntimeBundle;

impl ConfigWatcher {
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
        super::state::publish_requested_save(cfg, &self.store, &self.bundle_store, &self.control);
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
