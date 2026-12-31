use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use arc_swap::ArcSwap;
use domain::{AppConfig, ThemeName, ThemePalette, ThemeSpec};

use crate::theme_loader::{ThemeCatalog, ThemeSwatchEntry};

/// Consistent resolved runtime configuration and theme state published atomically.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeBundle {
    pub config: AppConfig,
    pub palette: ThemePalette,
    pub theme_names: Vec<String>,
    pub theme_swatches: Arc<[ThemeSwatchEntry]>,
    pub active_theme_spec: ThemeSpec,
    pub theme_generation: u64,
    pub blocked_apps: Arc<[String]>,
    pub notifications_generation: u64,
}

pub(crate) struct ControlState {
    pub(super) stop: bool,
    pub(super) pending_save: Option<(AppConfig, Arc<[String]>)>,
    pub(super) blocked_apps: Arc<[String]>,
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

pub(super) fn lock_state(control: &SharedControl) -> MutexGuard<'_, ControlState> {
    control
        .state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn build_bundle(
    cfg: AppConfig,
    blocked_apps: Arc<[String]>,
    catalog: &ThemeCatalog,
    previous: &RuntimeBundle,
) -> RuntimeBundle {
    let palette = catalog.resolve(&cfg.ui);
    let theme_generation = if palette != previous.palette {
        previous.theme_generation.wrapping_add(1)
    } else {
        previous.theme_generation
    };
    let notifications_changed = cfg.notifications.enabled != previous.config.notifications.enabled
        || blocked_apps.as_ref() != previous.blocked_apps.as_ref();
    let notifications_generation = if notifications_changed {
        previous.notifications_generation.wrapping_add(1)
    } else {
        previous.notifications_generation
    };
    let theme_swatches: Arc<[ThemeSwatchEntry]> = Arc::from(catalog.theme_swatches());
    let active_theme_spec = catalog.active_spec(cfg.ui.theme.as_str());
    RuntimeBundle {
        config: cfg,
        palette,
        theme_names: catalog.theme_names(),
        theme_swatches,
        active_theme_spec,
        theme_generation,
        blocked_apps,
        notifications_generation,
    }
}

pub(super) fn apply_bundle(
    cfg: AppConfig,
    blocked_apps: Arc<[String]>,
    catalog: &ThemeCatalog,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
) {
    let previous = bundle_store.load_full();
    let bundle = build_bundle(cfg, blocked_apps, catalog, &previous);
    store.store(Arc::new(cfg));
    bundle_store.store(Arc::new(bundle));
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
    let blocked_apps = Arc::clone(&guard.blocked_apps);
    apply_bundle(
        cfg,
        Arc::clone(&blocked_apps),
        &catalog,
        store,
        bundle_store,
    );
    guard.pending_save = Some((cfg, blocked_apps));
    control.wake.notify_one();
}

/// Publishes an externally modified config only when no save raced with the
/// poll snapshot (`expected_save_seq`) and no write-back is pending.
pub(super) fn publish_external_config(
    cfg: AppConfig,
    blocked_apps: Arc<[String]>,
    expected_save_seq: u64,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
    control: &SharedControl,
) -> bool {
    let catalog = lock_catalog(control);
    let mut guard = lock_state(control);
    if control.save_seq.load(Ordering::Acquire) != expected_save_seq || guard.pending_save.is_some()
    {
        return false;
    }
    guard.blocked_apps = Arc::clone(&blocked_apps);
    apply_bundle(cfg, blocked_apps, &catalog, store, bundle_store);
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
    let theme_swatches: Arc<[ThemeSwatchEntry]> = Arc::from(new_catalog.theme_swatches());
    let active_theme_spec = new_catalog.active_spec(previous.config.ui.theme.as_str());
    let bundle = RuntimeBundle {
        config: previous.config,
        palette,
        theme_names: new_catalog.theme_names(),
        theme_swatches,
        active_theme_spec,
        theme_generation: previous.theme_generation.wrapping_add(1),
        blocked_apps: Arc::clone(&previous.blocked_apps),
        notifications_generation: previous.notifications_generation,
    };
    *catalog = new_catalog;
    bundle_store.store(Arc::new(bundle));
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
}
