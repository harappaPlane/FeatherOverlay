use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use app::{ConfigWatcher, file_mtime, load_config_with_blocked};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "vr_overlay_notif_watcher_{name}_{}_{:?}",
            std::process::id(),
            thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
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

fn write_with_new_mtime(path: &Path, content: &str, prev_mtime: Option<std::time::SystemTime>) {
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(25));
        fs::write(path, content).expect("write config");
        if file_mtime(path) != prev_mtime {
            return;
        }
    }
}

#[test]
fn config_watcher_hot_reloads_and_preserves_blocked_apps_on_save_and_cycle_theme() {
    let temp = TempDirGuard::new("blocked_apps");
    let cfg_path = temp.path().join("config.toml");

    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    let gen0 = watcher.load_bundle().notifications_generation;

    // 1. External edit updates [notifications] and blocked_apps -> hot-reload increments gen.
    let edited = "[notifications]\nenabled = true\nhaptics_intensity = 0.65\nblocked_apps = [\"Discord\", \"Microsoft.Outlook\"]\n";
    let prev = file_mtime(&cfg_path);
    write_with_new_mtime(&cfg_path, edited, prev);
    assert!(
        wait_until(Duration::from_secs(2), || watcher.reload_count() >= 1),
        "external edit must hot-reload"
    );
    let b1 = watcher.load_bundle();
    assert!(b1.notifications_generation > gen0);
    assert!((b1.config.notifications.haptics_intensity - 0.65).abs() < 1e-5);
    assert_eq!(
        b1.blocked_apps.as_ref(),
        &["Discord".to_owned(), "Microsoft.Outlook".to_owned()]
    );

    // 2. request_save (SaveConfigAsync path) preserves blocked_apps on disk and in memory.
    let mut modified = b1.config;
    modified.ui.reduce_transparency = !modified.ui.reduce_transparency;
    let saves_before = watcher.save_count();
    watcher.request_save(modified);
    assert!(
        wait_until(Duration::from_secs(2), || watcher.save_count()
            > saves_before),
        "request_save must write back"
    );
    let (_, disk_blocked_after_save) =
        load_config_with_blocked(&cfg_path).expect("reload after request_save");
    assert_eq!(
        disk_blocked_after_save,
        vec!["Discord".to_owned(), "Microsoft.Outlook".to_owned()]
    );

    // 3. cycle_theme (CycleTheme path) preserves blocked_apps on disk and in bundle.
    let saves_before_theme = watcher.save_count();
    let _next = watcher.cycle_theme(modified);
    assert!(
        wait_until(Duration::from_secs(2), || watcher.save_count()
            > saves_before_theme),
        "cycle_theme must write back"
    );
    let b2 = watcher.load_bundle();
    assert_eq!(
        b2.blocked_apps.as_ref(),
        &["Discord".to_owned(), "Microsoft.Outlook".to_owned()]
    );
    let (_, disk_blocked_after_theme) =
        load_config_with_blocked(&cfg_path).expect("reload after cycle_theme");
    assert_eq!(
        disk_blocked_after_theme,
        vec!["Discord".to_owned(), "Microsoft.Outlook".to_owned()]
    );
}
