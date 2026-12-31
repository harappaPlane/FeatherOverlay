use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use app::{
    ConfigWatcher, ThemeCatalog, UiBridge, atomic_write_config_with_blocked,
    load_config_with_blocked,
};
use domain::{AppConfig, SettingsCategory, SettingsState, ThemeName, ThemePalette, UiConfig};
use ui_renderer::{MonitorTileInfo, SettingsSnapshot, ThemeSwatch};

fn swatch(name: &'static str, panel_rgb: [u8; 3], accent_rgb: [u8; 3]) -> ThemeSwatch<'static> {
    ThemeSwatch {
        name,
        panel_rgb,
        accent_rgb,
    }
}

fn tile(width: i32, height: i32, is_primary: bool) -> MonitorTileInfo {
    MonitorTileInfo {
        width,
        height,
        is_primary,
    }
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vr_settings_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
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

fn custom_config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.wrist.offset_x = 0.125;
    cfg.wrist.offset_y = -0.08;
    cfg.wrist.offset_z = 0.06;
    cfg.wrist.rotation_x_deg = -72.5;
    cfg.wrist.rotation_y_deg = 11.25;
    cfg.wrist.rotation_z_deg = 33.75;
    cfg.keyboard.repeat_enabled = false;
    cfg.keyboard.repeat_delay_ms = 725;
    cfg.keyboard.repeat_interval_ms = 85;
    cfg
}

#[test]
fn select_theme_by_index_preserves_blocked_apps_wrist_offsets_and_repeat_config() {
    let temp = TempDirGuard::new("select_theme");
    let cfg_path = temp.0.join("config.toml");
    let cfg = custom_config();
    let blocked = vec!["AppA".to_owned(), "AppB".to_owned()];
    atomic_write_config_with_blocked(&cfg_path, &cfg, &blocked).expect("write initial config");

    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    assert_eq!(watcher.load_bundle().config.ui.theme.as_str(), "charcoal");

    let _ = watcher.select_theme_by_index(1, cfg);
    let bundle = watcher.load_bundle();
    assert_eq!(bundle.config.ui.theme, ThemeName::from("paper").unwrap());
    let paper = ThemePalette::builtin("paper", &cfg.ui).unwrap();
    assert_eq!(bundle.palette, paper);
    assert!(bundle.theme_generation >= 1);
    assert_eq!(bundle.blocked_apps.as_ref(), blocked.as_slice());
    drop(bundle);

    assert!(wait_until(Duration::from_secs(2), || watcher.save_count() >= 1));
    let (disk_cfg, disk_blocked) =
        load_config_with_blocked(&cfg_path).expect("reload saved config");
    assert_eq!(disk_cfg.ui.theme.as_str(), "paper");
    assert_eq!(disk_blocked, blocked);
    assert_eq!(disk_cfg.wrist, cfg.wrist);
    assert_eq!(disk_cfg.keyboard, cfg.keyboard);
}

#[test]
fn unblock_notification_app_removes_only_target_and_preserves_config() {
    let temp = TempDirGuard::new("unblock_app");
    let cfg_path = temp.0.join("config.toml");
    let cfg = custom_config();
    let blocked = vec!["AppA".to_owned(), "AppB".to_owned(), "AppC".to_owned()];
    atomic_write_config_with_blocked(&cfg_path, &cfg, &blocked).expect("write initial config");
    let remaining = vec!["AppA".to_owned(), "AppC".to_owned()];

    let watcher = ConfigWatcher::with_poll_interval(&cfg_path, Duration::from_millis(20));
    let before = watcher.load_bundle().notifications_generation;

    assert!(watcher.unblock_notification_app(1, cfg));
    let bundle = watcher.load_bundle();
    assert_eq!(bundle.blocked_apps.as_ref(), remaining.as_slice());
    assert_eq!(bundle.notifications_generation, before + 1);
    drop(bundle);
    assert!(!watcher.unblock_notification_app(99, cfg));
    assert!(!watcher.unblock_notification_app(2, cfg));
    let bundle = watcher.load_bundle();
    assert_eq!(bundle.blocked_apps.as_ref(), remaining.as_slice());
    assert_eq!(bundle.notifications_generation, before + 1);
    drop(bundle);

    assert!(wait_until(Duration::from_secs(2), || watcher.save_count() >= 1));
    let (disk_cfg, disk_blocked) =
        load_config_with_blocked(&cfg_path).expect("reload saved config");
    assert_eq!(disk_blocked, remaining);
    assert_eq!(disk_cfg.wrist, cfg.wrist);
    assert_eq!(disk_cfg.keyboard, cfg.keyboard);
}

#[test]
fn ui_bridge_renders_settings_output_at_1024x728() {
    let ui = UiConfig::default();
    let charcoal = ThemePalette::builtin("charcoal", &ui).expect("charcoal");
    let mut bridge = UiBridge::new(charcoal, 0);
    let swatches = [
        swatch("charcoal", [16, 22, 36], [93, 202, 165]),
        swatch("paper", [242, 241, 236], [29, 138, 107]),
    ];
    let blocked_apps = vec!["AppA".to_owned(), "AppB".to_owned()];
    let monitors = [tile(1920, 1080, true), tile(2560, 1440, false)];
    let state = SettingsState {
        visible: true,
        active_category: SettingsCategory::Notifications,
        theme_count: swatches.len(),
        blocked_apps_count: blocked_apps.len(),
        ..SettingsState::default()
    };
    let snap = SettingsSnapshot {
        config: AppConfig::default(),
        state,
        theme_swatches: &swatches,
        blocked_apps: &blocked_apps,
        monitors: &monitors,
    };

    let out = bridge.render_settings_output(&snap);
    assert_eq!((out.width, out.height), (1024, 728));
    assert_eq!(out.pixels_rgba_pm.len(), (1024 * 728 * 4) as usize);

    let row_bytes = out.width as usize * 4;
    for y in 660..680 {
        let start = y as usize * row_bytes;
        let row = &out.pixels_rgba_pm[start..start + row_bytes];
        assert!(row.iter().all(|&b| b == 0), "gap row {y} not transparent");
    }
}

#[test]
fn theme_catalog_swatches_match_catalog_order() {
    let catalog = ThemeCatalog::builtin();
    let names = catalog.theme_names();
    let swatches = catalog.theme_swatches();
    assert_eq!(swatches.len(), 4);
    assert_eq!(swatches.len(), names.len());
    for (idx, swatch) in swatches.iter().enumerate() {
        assert_eq!(swatch.0, names[idx].as_str());
        assert_ne!(swatch.1, [0, 0, 0], "panel must be non-zero");
        assert_ne!(swatch.2, [0, 0, 0], "accent must be non-zero");
    }
}
