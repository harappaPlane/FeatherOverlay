use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use app::config_watcher::backup_config_path_for;
use app::{ConfigWatcher, file_mtime, load_config_file};
use domain::AppConfig;

const POLL: Duration = Duration::from_millis(20);
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vr_overlay_cfg_backup_{name}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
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
        thread::sleep(Duration::from_millis(15));
    }
    pred()
}

fn toml_of(cfg: &AppConfig) -> String {
    toml::to_string_pretty(cfg).expect("serialize config")
}

fn write_with_new_mtime(path: &Path, content: &str) {
    let prev = file_mtime(path);
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(25));
        fs::write(path, content).expect("write config");
        if file_mtime(path) != prev {
            return;
        }
    }
}

fn start_watching(name: &str, cfg: &AppConfig) -> (TempDir, PathBuf, ConfigWatcher) {
    let temp = TempDir::new(name);
    let cfg_path = temp.0.join("config.toml");
    fs::write(&cfg_path, toml_of(cfg)).expect("write valid config");
    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, POLL);
    assert_eq!(**watcher.load(), *cfg);
    (temp, cfg_path, watcher)
}

fn save_and_wait(watcher: &ConfigWatcher, cfg: AppConfig, expected: u64) {
    watcher.request_save(cfg);
    let reached = wait_until(Duration::from_secs(2), || watcher.save_count() >= expected);
    assert!(reached, "save_count < {expected}: {}", watcher.save_count());
}

#[test]
fn backup_config_path_targets_sibling_bak_file() {
    let temp = TempDir::new("path");
    let cfg_path = temp.0.join("config.toml");
    let expected = temp.0.join("config.toml.bak");
    assert_eq!(backup_config_path_for(&cfg_path), expected);
    let custom = temp.0.join("user-settings.toml");
    let expected_custom = temp.0.join("user-settings.toml.bak");
    assert_eq!(backup_config_path_for(&custom), expected_custom);
}

#[test]
fn invalid_startup_defaults_then_backs_up_original_once_on_save() {
    let temp = TempDir::new("invalid_startup");
    let cfg_path = temp.0.join("config.toml");
    let bak_path = backup_config_path_for(&cfg_path);
    let invalid = "[input]\nscroll_sensitivity = 20.0\n";
    fs::write(&cfg_path, invalid).expect("write invalid config");
    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, POLL);
    assert_eq!(**watcher.load(), AppConfig::default());
    thread::sleep(Duration::from_millis(120));
    assert!(!bak_path.exists(), "no .bak before write-back requested");
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), invalid);

    let first = AppConfig::default();
    save_and_wait(&watcher, first, 1);
    assert_eq!(fs::read_to_string(&bak_path).unwrap(), invalid);
    assert_eq!(load_config_file(&cfg_path).unwrap(), first);
    let mut second = first;
    second.display.opacity = 0.75;
    save_and_wait(&watcher, second, 2);
    assert_eq!(load_config_file(&cfg_path).unwrap(), second);
    let backup = fs::read_to_string(&bak_path).unwrap();
    assert_eq!(backup, invalid, "backup kept");
}

#[test]
fn syntax_error_startup_backs_up_exact_invalid_text_on_save() {
    let temp = TempDir::new("syntax_error");
    let cfg_path = temp.0.join("config.toml");
    let bak_path = backup_config_path_for(&cfg_path);
    let invalid = "this = [not valid toml\n";
    fs::write(&cfg_path, invalid).expect("write broken TOML");
    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, POLL);
    assert_eq!(**watcher.load(), AppConfig::default());
    assert!(!bak_path.exists());
    save_and_wait(&watcher, AppConfig::default(), 1);
    assert_eq!(fs::read_to_string(&bak_path).unwrap(), invalid);
    assert_eq!(load_config_file(&cfg_path).unwrap(), AppConfig::default());
}

#[test]
fn valid_startup_normal_saves_never_create_backup() {
    let initial = AppConfig::default();
    let (_temp, cfg_path, watcher) = start_watching("valid_normal", &initial);
    let bak_path = backup_config_path_for(&cfg_path);
    let mut saved = initial;
    saved.display.opacity = 0.75;
    save_and_wait(&watcher, saved, 1);
    assert!(!bak_path.exists(), "valid save must not create .bak");
    assert_eq!(load_config_file(&cfg_path).unwrap(), saved);
}

#[test]
fn external_invalid_hot_reload_failure_is_backed_up_on_save() {
    let initial = AppConfig::default();
    let (_temp, cfg_path, watcher) = start_watching("external_invalid", &initial);
    let bak_path = backup_config_path_for(&cfg_path);
    let invalid = "[display]\nopacity = 99.0\n";
    write_with_new_mtime(&cfg_path, invalid);
    thread::sleep(Duration::from_millis(150));
    assert_eq!(**watcher.load(), initial);
    assert_eq!(watcher.reload_count(), 0);
    assert!(!bak_path.exists(), "failed reload must not create .bak");

    let mut next = initial;
    next.performance.capture_fps = 90;
    save_and_wait(&watcher, next, 1);
    assert_eq!(fs::read_to_string(&bak_path).unwrap(), invalid);
    assert_eq!(load_config_file(&cfg_path).unwrap(), next);
}

#[test]
fn external_invalid_then_fixed_reload_does_not_backup_on_save() {
    let initial = AppConfig::default();
    let (_temp, cfg_path, watcher) = start_watching("external_fixed", &initial);
    let bak_path = backup_config_path_for(&cfg_path);
    write_with_new_mtime(&cfg_path, "[display]\nopacity = 99.0\n");
    thread::sleep(Duration::from_millis(150));
    assert_eq!(**watcher.load(), initial);
    let mut fixed = initial;
    fixed.performance.capture_fps = 60;
    write_with_new_mtime(&cfg_path, &toml_of(&fixed));
    assert!(
        wait_until(Duration::from_secs(2), || watcher.reload_count() >= 1),
        "expected fixed config to hot-reload"
    );
    assert_eq!(**watcher.load(), fixed);

    let mut saved = fixed;
    saved.performance.capture_fps = 75;
    save_and_wait(&watcher, saved, 1);
    assert!(!bak_path.exists(), "recovery save must not create .bak");
    assert_eq!(load_config_file(&cfg_path).unwrap(), saved);
}
