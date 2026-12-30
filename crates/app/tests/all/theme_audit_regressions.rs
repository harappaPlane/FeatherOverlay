use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use app::config_watcher::file_mtime;
use app::{ConfigWatcher, ThemeCatalog, ThemeLoadError, load_config_file};
use domain::{AppConfig, Rgba8, ThemeName};

const THEME_BODY: &str = r##"panel_bg = "#1016248C"
surface = "#FFFFFF14"
surface_muted = "#FFFFFF0A"
border = "#FFFFFF14"
text_primary = "#F4F6FA"
text_secondary = "#F4F6FA99"
accent = "#5DCAA5"
accent_text = "#0E141B"
warning = "#EF9F27"
danger = "#F09595"
"##;
const BUILTIN_THEMES: &str = include_str!("../../../../themes.toml");

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("vr_theme_audit_{name}_{}", std::process::id()));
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

fn write_new_mtime(path: &Path, content: &str, prev_mtime: Option<SystemTime>) {
    for _ in 0..200 {
        fs::write(path, content).expect("write test file");
        if file_mtime(path) != prev_mtime {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn theme_table(name: &str, panel_bg: &str) -> String {
    let body = THEME_BODY.replace("#1016248C", panel_bg);
    format!("[themes.\"{name}\"]\n{body}\n")
}

#[test]
fn parse_toml_skips_blank_and_overlong_theme_names() {
    let overlong = "a".repeat(65);
    let raw = format!(
        "{}{}{}",
        theme_table("   ", "#1016248C"),
        theme_table(&overlong, "#1016248C"),
        theme_table("kept", "#1016248C")
    );
    let catalog = ThemeCatalog::parse_toml(&raw).expect("valid theme must remain");
    assert_eq!(catalog.theme_names(), vec!["kept".to_owned()]);
}

#[test]
fn parse_toml_all_invalid_themes_returns_empty_error() {
    let raw = theme_table("broken", "#ZZZZZZ");
    let err = ThemeCatalog::parse_toml(&raw).expect_err("all invalid themes must Err");
    assert!(matches!(err, ThemeLoadError::Empty));
}

#[test]
fn all_invalid_themes_hot_reload_preserves_previous_valid_catalog() {
    let temp = TempDir::new("all_invalid_reload");
    let cfg_path = temp.0.join("config.toml");
    let themes_path = temp.0.join("themes.toml");
    let watcher = ConfigWatcher::with_paths(&cfg_path, &themes_path, Duration::from_millis(20));

    let custom = BUILTIN_THEMES.replace("#5DCAA5", "#FF0000");
    write_new_mtime(&themes_path, &custom, file_mtime(&themes_path));
    assert!(wait_until(Duration::from_secs(2), || watcher
        .theme_reload_count()
        >= 1));
    let before = watcher.load_bundle().clone();
    assert_eq!(before.palette.accent, Rgba8::parse_hex("#FF0000").unwrap());
    assert_eq!(before.theme_generation, 1);

    let invalid = theme_table("broken", "#ZZZZZZ");
    write_new_mtime(&themes_path, &invalid, file_mtime(&themes_path));
    thread::sleep(Duration::from_millis(160));
    let after = watcher.load_bundle().clone();
    assert_eq!(after.palette, before.palette);
    assert_eq!(after.theme_names, before.theme_names);
    assert_eq!(after.theme_generation, before.theme_generation);
    assert_eq!(watcher.theme_reload_count(), 1);
}

#[test]
fn request_save_vs_external_edits_does_not_diverge_memory_and_disk() {
    let temp = TempDir::new("save_race");
    let cfg_path = temp.0.join("config.toml");
    let themes_path = temp.0.join("themes.toml");
    let watcher = ConfigWatcher::with_paths(&cfg_path, &themes_path, Duration::from_millis(10));

    let mut stone_cfg = AppConfig::default();
    stone_cfg.ui.theme = ThemeName::from("stone").unwrap();
    let mut external_cfg = AppConfig::default();
    external_cfg.ui.theme = ThemeName::from("paper").unwrap();

    for idx in 0..8 {
        external_cfg.display.opacity = 0.5 + idx as f32 * 0.05;
        let external_toml = toml::to_string_pretty(&external_cfg).unwrap();
        write_new_mtime(&cfg_path, &external_toml, file_mtime(&cfg_path));
        watcher.request_save(stone_cfg);
    }
    let saves_before = watcher.save_count();
    watcher.request_save(stone_cfg);
    assert!(
        wait_until(Duration::from_secs(3), || {
            watcher.save_count() > saves_before
                && load_config_file(&cfg_path)
                    .map(|cfg| cfg.ui.theme.as_str() == "stone")
                    .unwrap_or(false)
        }),
        "final stone save did not settle on disk"
    );
    thread::sleep(Duration::from_millis(160));
    let memory_theme = watcher.load().ui.theme.as_str().to_owned();
    let bundle_theme = watcher.load_bundle().config.ui.theme.as_str().to_owned();
    let disk = load_config_file(&cfg_path).expect("final config must load");
    assert_eq!(memory_theme, "stone");
    assert_eq!(bundle_theme, memory_theme);
    assert_eq!(disk.ui.theme.as_str(), memory_theme);
}
