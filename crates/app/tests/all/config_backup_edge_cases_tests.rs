use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use app::config_watcher::{ConfigWatcher, backup_config_path_for, file_mtime, load_config_file};
use domain::AppConfig;

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vr_overlay_cfg_edge_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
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
        thread::sleep(Duration::from_millis(10));
    }
    pred()
}

fn write_with_new_mtime(path: &Path, bytes: &[u8]) {
    let prev = file_mtime(path);
    for _ in 0..25 {
        fs::write(path, bytes).expect("write config bytes");
        if file_mtime(path) != prev {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn non_utf8_config_is_backed_up_byte_for_byte_before_save() {
    let temp = TempDir::new("non_utf8");
    let cfg_path = temp.path().join("config.toml");
    let bak_path = backup_config_path_for(&cfg_path);
    // Shift-JIS / invalid UTF-8 bytes in a comment
    let raw_bytes: &[u8] = b"# \x82\xa0\x82\xa2\x82\xa4\n[display]\nopacity = 0.8\n";
    fs::write(&cfg_path, raw_bytes).expect("write non-utf8 config");

    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    assert_eq!(**watcher.load(), AppConfig::default());

    let mut next = AppConfig::default();
    next.display.opacity = 0.7;
    watcher.request_save(next);
    assert!(
        wait_until(Duration::from_secs(2), || watcher.save_count() >= 1),
        "save must succeed after raw-byte backup"
    );
    assert_eq!(fs::read(&bak_path).expect("read .bak bytes"), raw_bytes);
    assert_eq!(load_config_file(&cfg_path).expect("load saved"), next);
}

#[test]
fn backup_failure_aborts_overwrite_and_preserves_original_config() {
    let temp = TempDir::new("bak_fail");
    let cfg_path = temp.path().join("config.toml");
    let bak_path = backup_config_path_for(&cfg_path);
    let invalid = "[input]\nscroll_sensitivity = 20.0\n";
    fs::write(&cfg_path, invalid).expect("write invalid config");
    // Blocking directory at .bak path forces atomic rename to fail.
    fs::create_dir_all(&bak_path).expect("create blocking .bak directory");

    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    let mut next = AppConfig::default();
    next.display.opacity = 0.6;
    watcher.request_save(next);
    thread::sleep(Duration::from_millis(200));

    assert_eq!(watcher.save_count(), 0);
    assert_eq!(
        fs::read_to_string(&cfg_path).expect("read original"),
        invalid
    );
}

#[test]
fn immediate_save_after_external_invalidation_still_creates_backup() {
    let temp = TempDir::new("race_save");
    let cfg_path = temp.path().join("config.toml");
    let bak_path = backup_config_path_for(&cfg_path);
    let initial = AppConfig::default();
    fs::write(&cfg_path, toml::to_string_pretty(&initial).unwrap()).expect("write valid");

    // Long poll interval ensures no background poll runs before request_save wakes poller.
    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_secs(60));
    let invalid = "[input]\nscroll_sensitivity = 99.0\n";
    write_with_new_mtime(&cfg_path, invalid.as_bytes());

    let mut next = initial;
    next.display.opacity = 0.85;
    watcher.request_save(next);
    assert!(
        wait_until(Duration::from_secs(2), || watcher.save_count() >= 1),
        "expected save to complete"
    );
    assert_eq!(fs::read_to_string(&bak_path).expect("read .bak"), invalid);
    assert_eq!(load_config_file(&cfg_path).expect("load saved"), next);
}
