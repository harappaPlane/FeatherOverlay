use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

use arc_swap::ArcSwap;
use domain::AppConfig;

use super::SharedControl;
use super::io::{atomic_write_config, atomic_write_text, file_mtime, load_config_file};

/// Commented default `config.toml` template written on first launch when missing.
const DEFAULT_CONFIG_TEMPLATE: &str = include_str!("../../../../config.example.toml");

/// Loads `path` (or writes a default `config.toml` when missing) and returns its initial mtime.
pub(super) fn load_or_init(path: &Path) -> (AppConfig, Option<SystemTime>) {
    if !path.exists() {
        let default_cfg = AppConfig::default();
        let mtime = match atomic_write_text(path, DEFAULT_CONFIG_TEMPLATE) {
            Ok(mtime) => mtime,
            Err(err) => {
                eprintln!(
                    "[config] initial default config write failed ({err}); using in-memory defaults"
                );
                None
            }
        };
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

/// Background poller: services pending atomic write-backs and reloads on external mtime changes.
pub(super) fn poller_loop(
    path: &Path,
    store: &ArcSwap<AppConfig>,
    control: &SharedControl,
    poll_interval: Duration,
    mut last_seen_mtime: Option<SystemTime>,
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

        if let Some(cfg) = pending_save {
            match atomic_write_config(path, &cfg) {
                Ok(written_mtime) => {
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

        match load_config_file(path) {
            Ok(cfg) => {
                store.store(Arc::new(cfg));
                control.reload_count.fetch_add(1, Ordering::Release);
                eprintln!("[config] reloaded {}", path.display());
            }
            Err(err) => {
                eprintln!("[config] hot-reload ignored ({err}); keeping previous valid config");
            }
        }
    }
}
