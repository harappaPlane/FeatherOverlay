use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

use arc_swap::ArcSwap;
use domain::AppConfig;

use super::RuntimeBundle;
use super::file_serde::{atomic_write_config_with_blocked, load_config_with_blocked};
use super::io::{atomic_write_text, backup_invalid_config, file_mtime};
use super::state::{SharedControl, publish_external_config, publish_themes};
use crate::theme_loader::load_themes_file;

/// Commented default `config.toml` template written on first launch when missing.
const DEFAULT_CONFIG_TEMPLATE: &str = include_str!("../../../../config.example.toml");

/// Loads `path` (or writes a default `config.toml` when missing) and returns its
/// initial `blocked_apps`, mtime, plus whether the on-disk config is invalid.
pub(super) fn load_or_init(path: &Path) -> (AppConfig, Vec<String>, Option<SystemTime>, bool) {
    if !path.exists() {
        let default_cfg = AppConfig::default();
        let mtime = match atomic_write_text(path, DEFAULT_CONFIG_TEMPLATE) {
            Ok(mtime) => mtime,
            Err(err) => {
                log::warn!(
                    "[config] initial default config write failed ({err}); using in-memory defaults"
                );
                None
            }
        };
        return (default_cfg, Vec::new(), mtime, false);
    }
    let mtime = file_mtime(path);
    match load_config_with_blocked(path) {
        Ok((cfg, blocked_apps)) => (cfg, blocked_apps, mtime, false),
        Err(err) => {
            log::warn!("[config] initial load failed ({err}); using default config");
            (AppConfig::default(), Vec::new(), mtime, true)
        }
    }
}

/// Last observed modification times for the two watched files.
pub(super) struct WatchMtimes {
    pub(super) config: Option<SystemTime>,
    pub(super) themes: Option<SystemTime>,
    pub(super) disk_invalid: bool,
}

/// Background poller: services pending atomic write-backs and reloads on external
/// mtime changes for both `config.toml` and `themes.toml`.
pub(super) fn poller_loop(
    path: &Path,
    themes_path: &Path,
    store: &ArcSwap<AppConfig>,
    bundle_store: &ArcSwap<RuntimeBundle>,
    control: &SharedControl,
    poll_interval: Duration,
    mut mtimes: WatchMtimes,
) {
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

        if let Some((cfg, blocked_apps)) = pending_save {
            let pre_save_mtime = file_mtime(path);
            if pre_save_mtime.is_some() && pre_save_mtime != mtimes.config {
                mtimes.config = pre_save_mtime;
                mtimes.disk_invalid = load_config_with_blocked(path).is_err();
            }
            let mut backup_ok = true;
            if mtimes.disk_invalid && path.exists() {
                match backup_invalid_config(path) {
                    Ok(bak_path) => {
                        log::warn!(
                            "[config] backed up invalid config to {}",
                            bak_path.display()
                        );
                    }
                    Err(err) => {
                        log::error!(
                            "[config] backup failed ({err}); aborting config overwrite to protect user settings"
                        );
                        backup_ok = false;
                    }
                }
            }
            if backup_ok {
                match atomic_write_config_with_blocked(path, &cfg, &blocked_apps) {
                    Ok(written_mtime) => {
                        mtimes.config = written_mtime;
                        mtimes.disk_invalid = false;
                        control.save_count.fetch_add(1, Ordering::Release);
                    }
                    Err(err) => {
                        log::error!("[config] atomic write failed: {err}");
                    }
                }
            }
        }

        if should_stop {
            break;
        }

        let seen_save_seq = control.save_seq.load(Ordering::Acquire);
        let current_mtime = file_mtime(path);
        if current_mtime.is_some() && current_mtime != mtimes.config {
            mtimes.config = current_mtime;
            match load_config_with_blocked(path) {
                Ok((cfg, blocked_apps)) => {
                    mtimes.disk_invalid = false;
                    let blocked_apps: Arc<[String]> = Arc::from(blocked_apps);
                    if publish_external_config(
                        cfg,
                        blocked_apps,
                        seen_save_seq,
                        store,
                        bundle_store,
                        control,
                    ) {
                        control.reload_count.fetch_add(1, Ordering::Release);
                        log::info!("[config] reloaded {}", path.display());
                    } else {
                        log::info!(
                            "[config] stale external reload skipped for {}",
                            path.display()
                        );
                    }
                }
                Err(err) => {
                    mtimes.disk_invalid = true;
                    log::warn!(
                        "[config] hot-reload ignored ({err}); keeping previous valid config"
                    );
                }
            }
        }

        let current_themes_mtime = file_mtime(themes_path);
        if current_themes_mtime.is_some() && current_themes_mtime != mtimes.themes {
            mtimes.themes = current_themes_mtime;
            match load_themes_file(themes_path) {
                Ok(catalog) => {
                    publish_themes(catalog, bundle_store, control);
                    control.theme_reload_count.fetch_add(1, Ordering::Release);
                    log::info!("[themes] reloaded {}", themes_path.display());
                }
                Err(err) => {
                    log::warn!(
                        "[themes] hot-reload ignored ({err}); keeping previous valid themes"
                    );
                }
            }
        }
    }
}
