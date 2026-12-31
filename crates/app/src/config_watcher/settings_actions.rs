use std::sync::Arc;
use std::sync::atomic::Ordering;

use domain::{AppConfig, ThemeName};

use super::ConfigWatcher;
use super::state::{apply_bundle, lock_catalog, lock_state};

impl ConfigWatcher {
    /// Selects the catalog theme at `index` (no-op if out of bounds), publishes an
    /// updated bundle, and queues an atomic write-back preserving `current_cfg`.
    pub fn select_theme_by_index(&self, index: usize, mut current_cfg: AppConfig) -> AppConfig {
        let catalog = lock_catalog(&self.control);
        let mut guard = lock_state(&self.control);
        let Some(name) = catalog.theme_name_at(index) else {
            return current_cfg;
        };
        if let Ok(next) = ThemeName::from(name) {
            current_cfg.ui.theme = next;
        }
        self.control.save_seq.fetch_add(1, Ordering::AcqRel);
        let blocked_apps = Arc::clone(&guard.blocked_apps);
        apply_bundle(
            current_cfg,
            Arc::clone(&blocked_apps),
            &catalog,
            &self.store,
            &self.bundle_store,
        );
        guard.pending_save = Some((current_cfg, blocked_apps));
        self.control.wake.notify_one();
        current_cfg
    }

    /// Removes the blocked app at `index` (returns `false` if out of bounds), publishes
    /// an updated bundle, and queues an atomic write-back preserving `current_cfg`.
    pub fn unblock_notification_app(&self, index: usize, current_cfg: AppConfig) -> bool {
        let catalog = lock_catalog(&self.control);
        let mut guard = lock_state(&self.control);
        if index >= guard.blocked_apps.len() {
            return false;
        }
        let mut remaining = Vec::with_capacity(guard.blocked_apps.len() - 1);
        for (i, app) in guard.blocked_apps.iter().enumerate() {
            if i != index {
                remaining.push(app.clone());
            }
        }
        let blocked_apps: Arc<[String]> = Arc::from(remaining);
        guard.blocked_apps = Arc::clone(&blocked_apps);
        self.control.save_seq.fetch_add(1, Ordering::AcqRel);
        apply_bundle(
            current_cfg,
            Arc::clone(&blocked_apps),
            &catalog,
            &self.store,
            &self.bundle_store,
        );
        guard.pending_save = Some((current_cfg, blocked_apps));
        self.control.wake.notify_one();
        true
    }
}
