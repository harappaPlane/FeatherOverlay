use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};

use arc_swap::ArcSwap;
use domain::{AppConfig, ThemeName, ThemePalette};

use crate::theme_loader::ThemeCatalog;

/// Consistent resolved runtime configuration and theme state published atomically.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeBundle {
    pub config: AppConfig,
    pub palette: ThemePalette,
    pub theme_names: Vec<String>,
    pub theme_generation: u64,
}

pub(crate) struct ControlState {
    pub(super) stop: bool,
    pub(super) pending_save: Option<AppConfig>,
}

pub(crate) struct SharedControl {
    pub(super) state: Mutex<ControlState>,
    pub(super) wake: Condvar,
    pub(super) catalog: Mutex<ThemeCatalog>,
    pub(super) reload_count: AtomicU64,
    pub(super) save_count: AtomicU64,
    pub(super) save_seq: AtomicU64,
    pub(super) theme_reload_count: AtomicU64,
}

pub(super) fn lock_catalog(control: &SharedControl) -> MutexGuard<'_, ThemeCatalog> {
    control
        .catalog
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_state(control: &SharedControl) -> MutexGuard<'_, ControlState> {
    control
        .state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn build_bundle(cfg: AppConfig, catalog: &ThemeCatalog, previous: &RuntimeBundle) -> RuntimeBundle {
    let palette = catalog.resolve(&cfg.ui);
    let theme_generation = if palette != previous.palette {
        previous.theme_generation.wrapping_add(1)
    } else {
        previous.theme_generation
    };
    RuntimeBundle {
        config: cfg,
        palette,
        theme_names: catalog.theme_names(),
        theme_generation,
    }
}

fn apply_bundle(
    cfg: AppConfig,
    catalog: &ThemeCatalog,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
) {
    let previous = bundle_store.load_full();
    let bundle = build_bundle(cfg, catalog, &previous);
    store.store(std::sync::Arc::new(cfg));
    bundle_store.store(std::sync::Arc::new(bundle));
}

/// Publishes a user-requested save immediately and queues the write-back,
/// advancing the save sequence so stale external reloads are discarded.
pub(super) fn publish_requested_save(
    cfg: AppConfig,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
    control: &SharedControl,
) {
    let catalog = lock_catalog(control);
    let mut guard = lock_state(control);
    control.save_seq.fetch_add(1, Ordering::AcqRel);
    apply_bundle(cfg, &catalog, store, bundle_store);
    guard.pending_save = Some(cfg);
    control.wake.notify_one();
}

/// Publishes an externally modified config only when no save raced with the
/// poll snapshot (`expected_save_seq`) and no write-back is pending.
pub(super) fn publish_external_config(
    cfg: AppConfig,
    expected_save_seq: u64,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
    control: &SharedControl,
) -> bool {
    let catalog = lock_catalog(control);
    let guard = lock_state(control);
    if control.save_seq.load(Ordering::Acquire) != expected_save_seq || guard.pending_save.is_some()
    {
        return false;
    }
    apply_bundle(cfg, &catalog, store, bundle_store);
    true
}

pub(super) fn publish_themes(
    new_catalog: ThemeCatalog,
    bundle_store: &ArcSwap<RuntimeBundle>,
    control: &SharedControl,
) {
    let mut catalog = lock_catalog(control);
    let previous = bundle_store.load_full();
    let palette = new_catalog.resolve(&previous.config.ui);
    let bundle = RuntimeBundle {
        config: previous.config,
        palette,
        theme_names: new_catalog.theme_names(),
        theme_generation: previous.theme_generation.wrapping_add(1),
    };
    *catalog = new_catalog;
    bundle_store.store(std::sync::Arc::new(bundle));
}

impl super::ConfigWatcher {
    /// Cycles `current_cfg.ui.theme` to the next catalog theme, publishes the new
    /// palette and generation immediately, and queues an asynchronous write-back.
    pub fn cycle_theme(&self, mut current_cfg: AppConfig) -> AppConfig {
        let catalog = lock_catalog(&self.control);
        let mut guard = lock_state(&self.control);
        let next_name = catalog.next_theme_name(current_cfg.ui.theme.as_str());
        if let Ok(next) = ThemeName::from(next_name) {
            current_cfg.ui.theme = next;
        }
        self.control.save_seq.fetch_add(1, Ordering::AcqRel);
        apply_bundle(current_cfg, &catalog, &self.store, &self.bundle_store);
        guard.pending_save = Some(current_cfg);
        self.control.wake.notify_one();
        current_cfg
    }
}
