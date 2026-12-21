use std::sync::atomic::AtomicU64;
use std::sync::{Condvar, Mutex, MutexGuard};

use arc_swap::ArcSwap;
use domain::{AppConfig, ThemePalette};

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
    pub(super) theme_reload_count: AtomicU64,
}

pub(super) fn lock_catalog(control: &SharedControl) -> MutexGuard<'_, ThemeCatalog> {
    control
        .catalog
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

pub(super) fn publish_config(
    cfg: AppConfig,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
    control: &SharedControl,
) {
    let catalog = lock_catalog(control);
    let previous = bundle_store.load_full();
    let bundle = build_bundle(cfg, &catalog, &previous);
    store.store(std::sync::Arc::new(cfg));
    bundle_store.store(std::sync::Arc::new(bundle));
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
