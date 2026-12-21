use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use app::{ConfigWatcher, load_config_file, should_refresh_monitors, should_restart_wgc};
use domain::ThemeName;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "vr_overlay_pack_i_{name}_{}_{:?}",
            std::process::id(),
            thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return true;
        }
        thread::sleep(Duration::from_millis(15));
    }
    pred()
}

#[test]
fn recovery_edge_cases_handle_zero_window_idle_and_missing_referenced_monitors() {
    // 0-window idle (no close, no layout change, no missing referenced monitor) -> false.
    assert!(!should_refresh_monitors(false, false, false));

    // Closed or layout change always triggers refresh.
    assert!(should_refresh_monitors(false, true, false));
    assert!(should_refresh_monitors(true, false, false));

    // Referenced window exists with inactive capture -> retry.
    assert!(should_refresh_monitors(false, false, true));
    assert!(should_refresh_monitors(false, true, true));
    assert!(should_refresh_monitors(true, false, true));

    // WGC restart on close, zero-monitor stop, recovery, and steady state.
    assert!(should_restart_wgc(true, Some(10), Some(10), Some(10)));
    assert!(should_restart_wgc(false, Some(10), None, Some(10)));
    assert!(!should_restart_wgc(false, None, None, None));
    assert!(should_restart_wgc(false, None, Some(20), None));
    assert!(should_restart_wgc(false, Some(20), Some(20), None));
    assert!(!should_restart_wgc(false, Some(20), Some(20), Some(20)));
    assert!(should_restart_wgc(false, Some(10), Some(20), Some(10)));
}

#[test]
fn config_watcher_cycle_theme_wraps_updates_generation_and_saves_atomically() {
    let temp = TempDirGuard::new("cycle_theme");
    let cfg_path = temp.path().join("config.toml");
    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));

    let initial = watcher.load_bundle().clone();
    let charcoal = ThemeName::from("charcoal").expect("theme");
    assert_eq!(initial.config.ui.theme, charcoal);
    assert_eq!(initial.theme_generation, 0);
    for name in ["charcoal", "paper", "stone", "midnight"] {
        assert!(initial.theme_names.iter().any(|n| n == name));
    }

    let mut current = initial.config;
    for (idx, expected) in ["paper", "stone", "midnight", "charcoal"]
        .into_iter()
        .enumerate()
    {
        let before = watcher.load_bundle().palette;
        let next = watcher.cycle_theme(current);
        let expected_name = ThemeName::from(expected).expect("theme");
        assert_eq!(next.ui.theme, expected_name);
        let bundle = watcher.load_bundle();
        assert_eq!(bundle.config, next);
        assert_eq!(watcher.load().ui.theme, expected_name);
        assert_eq!(bundle.theme_generation, idx as u64 + 1);
        assert_ne!(bundle.palette, before, "palette must update for {expected}");
        current = next;
    }

    assert!(
        wait_until(Duration::from_secs(2), || watcher.save_count() >= 1),
        "cycle_theme must trigger an asynchronous atomic write-back"
    );
    assert!(
        wait_until(Duration::from_secs(2), || {
            load_config_file(&cfg_path).is_ok_and(|disk| disk == **watcher.load())
        }),
        "saved config.toml must match the latest in-memory config"
    );
    assert_eq!(
        watcher.reload_count(),
        0,
        "self-write from cycle_theme must not trigger a self-reload"
    );

    let leftover_tmps: Vec<_> = fs::read_dir(temp.path())
        .expect("read temp dir")
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
        .collect();
    assert!(
        leftover_tmps.is_empty(),
        "temporary files remained: {leftover_tmps:?}"
    );
}
