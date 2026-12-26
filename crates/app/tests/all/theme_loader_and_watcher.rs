use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use app::config_watcher::file_mtime;
use app::{ConfigWatcher, ThemeCatalog, ThemeLoadError, load_config_file, load_themes_file};
use domain::{AppConfig, Rgba8, ThemeName, ThemePalette, UiConfig};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vr_theme_{name}_{}", std::process::id()));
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

fn write_with_new_mtime(path: &Path, content: &str, prev_mtime: Option<SystemTime>) {
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(25));
        fs::write(path, content).expect("write test file");
        if file_mtime(path) != prev_mtime {
            return;
        }
    }
}

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn workspace_themes_toml_parses_with_all_four_builtin_themes() {
    let catalog = load_themes_file(&workspace_root().join("themes.toml")).unwrap();
    let names = catalog.theme_names();
    for required in ["charcoal", "paper", "stone", "midnight"] {
        assert!(names.iter().any(|n| n == required), "missing {required}");
    }
}

#[test]
fn parse_toml_invalid_hex_falls_back_to_charcoal_and_syntax_error_errs() {
    let raw = fs::read_to_string(workspace_root().join("themes.toml"))
        .unwrap()
        .replace("#1016248C", "#ZZZZZZ");
    let catalog = ThemeCatalog::parse_toml(&raw).expect("invalid theme skipped safely");
    let ui = UiConfig {
        theme: ThemeName::from("charcoal").unwrap(),
        ..UiConfig::default()
    };
    assert_eq!(catalog.resolve(&ui), ThemePalette::default_charcoal(&ui));
    let err = ThemeCatalog::parse_toml("[themes.charcoal").expect_err("syntax error must Err");
    assert!(matches!(err, ThemeLoadError::Parse(_)));
}

#[test]
fn load_or_init_creates_missing_file_and_falls_back_on_corrupt_file() {
    let temp = TempDirGuard::new("load_or_init");
    let path = temp.path().join("themes.toml");
    let (catalog, mtime) = ThemeCatalog::load_or_init(&path);
    assert!(path.exists() && mtime.is_some());
    let builtin_names = ThemeCatalog::builtin().theme_names();
    assert_eq!(catalog.theme_names(), builtin_names);
    let ui = UiConfig::default();
    assert_eq!(catalog.resolve(&ui), ThemePalette::default_charcoal(&ui));
    let corrupt = temp.path().join("corrupt_themes.toml");
    fs::write(&corrupt, "not = [valid toml").expect("write corrupt file");
    let (fallback, _) = ThemeCatalog::load_or_init(&corrupt);
    assert_eq!(fallback.theme_names(), builtin_names);
}

#[test]
fn watcher_auto_creates_files_and_hot_reloads_config_and_themes() {
    let temp = TempDirGuard::new("dual_watch");
    let cfg_path = temp.path().join("config.toml");
    let themes_path = temp.path().join("themes.toml");
    let watcher = ConfigWatcher::with_paths(&cfg_path, &themes_path, Duration::from_millis(20));
    assert!(cfg_path.exists() && themes_path.exists());
    let initial = watcher.load_bundle();
    assert_eq!(
        initial.palette,
        ThemePalette::default_charcoal(&AppConfig::default().ui)
    );
    assert_eq!(
        (initial.theme_generation, initial.theme_names.len()),
        (0, 4)
    );
    drop(initial);

    let mut paper_cfg = AppConfig::default();
    paper_cfg.ui.theme = ThemeName::from("paper").unwrap();
    paper_cfg.ui.reduce_transparency = true;
    let paper_toml = toml::to_string_pretty(&paper_cfg).unwrap();
    write_with_new_mtime(&cfg_path, &paper_toml, file_mtime(&cfg_path));
    assert!(wait_until(Duration::from_secs(2), || watcher
        .reload_count()
        >= 1));
    let reloaded = watcher.load_bundle();
    assert_eq!(reloaded.config.ui.theme.as_str(), "paper");
    let expected_paper = ThemePalette::builtin("paper", &paper_cfg.ui).unwrap();
    assert_eq!(reloaded.palette, expected_paper);
    assert!(reloaded.palette.panel_bg.a() >= 224);
    assert_eq!(reloaded.theme_generation, 1);
    drop(reloaded);

    let custom = fs::read_to_string(workspace_root().join("themes.toml"))
        .unwrap()
        .replace("#1D8A6B", "#FF0000");
    write_with_new_mtime(&themes_path, &custom, file_mtime(&themes_path));
    assert!(wait_until(Duration::from_secs(2), || watcher
        .theme_reload_count()
        >= 1));
    let reloads_before_corrupt = watcher.reload_count();
    let valid_palette = {
        let bundle = watcher.load_bundle();
        assert_eq!(bundle.palette.accent, Rgba8::parse_hex("#FF0000").unwrap());
        assert_eq!((bundle.theme_generation, bundle.theme_names.len()), (2, 4));
        bundle.palette
    };
    write_with_new_mtime(
        &themes_path,
        "this is [not valid toml",
        file_mtime(&themes_path),
    );
    thread::sleep(Duration::from_millis(140));
    let bundle = watcher.load_bundle();
    assert_eq!(bundle.palette, valid_palette);
    assert_eq!(bundle.theme_generation, 2);
    assert_eq!(watcher.theme_reload_count(), 1);
    assert_eq!(watcher.reload_count(), reloads_before_corrupt);
}

#[test]
fn request_save_updates_bundle_immediately_and_suppresses_self_reload() {
    let temp = TempDirGuard::new("request_save");
    let cfg_path = temp.path().join("config.toml");
    let themes_path = temp.path().join("themes.toml");
    let watcher = ConfigWatcher::with_paths(&cfg_path, &themes_path, Duration::from_millis(20));
    assert_eq!(watcher.load_bundle().theme_generation, 0);

    let mut modified = **watcher.load();
    modified.ui.theme = ThemeName::from("stone").unwrap();
    watcher.request_save(modified);
    let saved = watcher.load_bundle();
    assert_eq!(saved.config.ui.theme.as_str(), "stone");
    assert_eq!(
        saved.palette,
        ThemePalette::builtin("stone", &modified.ui).unwrap()
    );
    assert_eq!(saved.theme_generation, 1);
    drop(saved);
    assert!(wait_until(Duration::from_secs(2), || watcher.save_count() >= 1));
    thread::sleep(Duration::from_millis(140));
    assert_eq!(watcher.reload_count(), 0);
    assert_eq!(watcher.theme_reload_count(), 0);
    assert_eq!(watcher.load_bundle().theme_generation, 1);
    let disk = load_config_file(&cfg_path).unwrap();
    assert_eq!(disk.ui.theme.as_str(), "stone");

    let mut external = modified;
    external.ui.theme = ThemeName::from("paper").unwrap();
    let external_toml = toml::to_string_pretty(&external).unwrap();
    write_with_new_mtime(&cfg_path, &external_toml, file_mtime(&cfg_path));
    assert!(wait_until(Duration::from_secs(2), || watcher
        .reload_count()
        >= 1));
    let bundle = watcher.load_bundle();
    assert_eq!(
        bundle.palette,
        ThemePalette::builtin("paper", &external.ui).unwrap()
    );
    assert_eq!(bundle.theme_generation, 2);
}
