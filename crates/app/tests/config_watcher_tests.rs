use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use app::{ConfigWatcher, atomic_write_config, file_mtime, load_config_file};
use domain::AppConfig;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "vr_overlay_test_{name}_{}_{:?}",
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

/// Writes `content` ensuring the filesystem mtime advances past `prev_mtime`.
fn write_with_new_mtime(path: &Path, content: &str, prev_mtime: Option<std::time::SystemTime>) {
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(25));
        fs::write(path, content).expect("write config file");
        if file_mtime(path) != prev_mtime {
            return;
        }
    }
}

#[test]
fn config_example_toml_parses_and_validates() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let example_path = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .join("config.example.toml");

    let cfg = load_config_file(&example_path).expect("config.example.toml should parse & validate");
    assert_eq!(cfg, AppConfig::default());
}

#[test]
fn hot_reload_updates_arc_swap_and_ignores_invalid_updates() {
    let temp = TempDirGuard::new("hot_reload");
    let cfg_path = temp.path().join("config.toml");

    let mut initial = AppConfig::default();
    initial.performance.input_fps = 90;
    atomic_write_config(&cfg_path, &initial).expect("write initial config");

    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    assert_eq!(watcher.load().performance.input_fps, 90);
    assert_eq!(watcher.reload_count(), 0);

    // 1. Valid external update triggers hot-reload.
    let mut updated = initial;
    updated.performance.input_fps = 120;
    updated.display.opacity = 0.75;
    let updated_toml = toml::to_string_pretty(&updated).expect("serialize updated");
    let prev_mtime = file_mtime(&cfg_path);
    write_with_new_mtime(&cfg_path, &updated_toml, prev_mtime);

    assert!(
        wait_until(Duration::from_secs(2), || watcher.reload_count() >= 1),
        "expected external update to trigger reload"
    );
    let loaded = watcher.load();
    assert_eq!(loaded.performance.input_fps, 120);
    assert!((loaded.display.opacity - 0.75).abs() < 1e-6);
    let reloads_after_valid = watcher.reload_count();

    // 2. Syntax error preserves the previous valid Arc<AppConfig>.
    let prev_mtime = file_mtime(&cfg_path);
    write_with_new_mtime(&cfg_path, "this = [not valid toml", prev_mtime);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(watcher.load().performance.input_fps, 120);
    assert_eq!(watcher.reload_count(), reloads_after_valid);

    // 3. Out-of-range value also preserves the previous valid Arc<AppConfig>.
    let mut invalid = updated;
    invalid.performance.input_fps = 9999; // max is 240
    let invalid_toml = toml::to_string_pretty(&invalid).expect("serialize out-of-range");
    let prev_mtime = file_mtime(&cfg_path);
    write_with_new_mtime(&cfg_path, &invalid_toml, prev_mtime);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(watcher.load().performance.input_fps, 120);
    assert_eq!(watcher.reload_count(), reloads_after_valid);
}

#[test]
fn atomic_save_cleans_temp_files_and_suppresses_self_reload() {
    let temp = TempDirGuard::new("atomic_save");
    let cfg_path = temp.path().join("config.toml");

    // Starting on a non-existent file initializes default commented config.toml template.
    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    assert!(cfg_path.exists());
    let init_raw = fs::read_to_string(&cfg_path).expect("read initialized config.toml");
    assert!(
        init_raw.contains('#'),
        "initial config.toml should be written from the commented template"
    );
    assert_eq!(
        load_config_file(&cfg_path).expect("initial template must parse"),
        AppConfig::default()
    );
    assert_eq!(watcher.reload_count(), 0);

    let mut modified = **watcher.load();
    modified.performance.capture_fps = 60;
    modified.display.diagonal_meters = 1.65;

    watcher.request_save(modified);
    assert!(
        wait_until(Duration::from_secs(2), || watcher.save_count() >= 1),
        "expected background save_count to increment"
    );

    // Wait several poll cycles to verify self-reload suppression guard holds.
    thread::sleep(Duration::from_millis(120));
    assert_eq!(
        watcher.reload_count(),
        0,
        "self-write must not trigger a self-reload"
    );

    let disk_cfg = load_config_file(&cfg_path).expect("saved config should be valid TOML");
    assert_eq!(disk_cfg.performance.capture_fps, 60);
    assert!((disk_cfg.display.diagonal_meters - 1.65).abs() < 1e-6);

    // Verify no leftover temp files remain in the directory.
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
