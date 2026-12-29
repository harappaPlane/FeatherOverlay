use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use app::{atomic_write_config, load_config_file};
use domain::{
    AppConfig, AppState, FrameInput, KeyboardLayoutKind, KeyboardSize, MonitorLayout,
    new_command_buffer,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vr_overlay_kb_cfg_{label}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp config dir");
        Self(dir)
    }

    fn config_path(&self) -> PathBuf {
        self.0.join("config.toml")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_config(path: &Path, content: &str) {
    fs::write(path, content).expect("write test config");
}

#[test]
fn keyboard_haptics_intensity_defaults_to_0_60() {
    let cfg = AppConfig::default();
    assert!(
        (cfg.keyboard.haptics_intensity - 0.60).abs() < 1e-6,
        "default keyboard.haptics_intensity = {}",
        cfg.keyboard.haptics_intensity
    );
}

#[test]
fn keyboard_haptics_intensity_parses_from_toml() {
    let temp = TempDir::new("parse");
    let path = temp.config_path();
    write_config(&path, "[keyboard]\nhaptics_intensity = 0.83\n");

    let loaded = load_config_file(&path).expect("parse keyboard haptics intensity");
    assert!(
        (loaded.keyboard.haptics_intensity - 0.83).abs() < 1e-5,
        "expected 0.83, got {}",
        loaded.keyboard.haptics_intensity
    );
}

#[test]
fn omitted_keyboard_haptics_intensity_loads_default_0_60() {
    let temp = TempDir::new("omitted");
    let path = temp.config_path();
    write_config(&path, "[keyboard]\nlayout = \"us\"\nsize = \"full-size\"\n");

    let loaded = load_config_file(&path).expect("parse keyboard section without haptics");
    assert!(
        (loaded.keyboard.haptics_intensity - 0.60).abs() < 1e-6,
        "omitted field must fall back to 0.60, got {}",
        loaded.keyboard.haptics_intensity
    );
    assert_eq!(loaded.keyboard.layout, KeyboardLayoutKind::Us);
    assert_eq!(loaded.keyboard.size, KeyboardSize::FullSize);
}

#[test]
fn keyboard_haptics_intensity_survives_atomic_write_round_trip() {
    for intensity in [0.0_f32, 0.37, 0.85, 1.0] {
        let temp = TempDir::new("roundtrip");
        let path = temp.config_path();
        let mut cfg = AppConfig::default();
        cfg.keyboard.layout = KeyboardLayoutKind::Us;
        cfg.keyboard.size = KeyboardSize::FullSize;
        cfg.keyboard.width_meters = 1.1;
        cfg.keyboard.tilt_degrees = 32.0;
        cfg.keyboard.haptics_intensity = intensity;

        let mtime = atomic_write_config(&path, &cfg).expect("atomic write must succeed");
        assert!(mtime.is_some());

        let loaded = load_config_file(&path).expect("reload written config");
        assert!(
            (loaded.keyboard.haptics_intensity - intensity).abs() < 1e-5,
            "round-trip lost intensity {intensity}, got {}",
            loaded.keyboard.haptics_intensity
        );
        assert_eq!(loaded.keyboard.layout, KeyboardLayoutKind::Us);
        assert_eq!(loaded.keyboard.size, KeyboardSize::FullSize);
        assert!((loaded.keyboard.width_meters - 1.1).abs() < 1e-5);
        assert!((loaded.keyboard.tilt_degrees - 32.0).abs() < 1e-5);
        loaded
            .validate()
            .expect("round-tripped config must validate");
    }
}

#[test]
fn keyboard_haptics_intensity_out_of_range_is_rejected() {
    let temp = TempDir::new("invalid");
    let path = temp.config_path();
    write_config(&path, "[keyboard]\nhaptics_intensity = 1.5\n");
    assert!(load_config_file(&path).is_err());

    write_config(&path, "[keyboard]\nhaptics_intensity = -0.1\n");
    assert!(load_config_file(&path).is_err());
}

#[test]
fn keyboard_haptics_config_is_observed_by_domain_state() {
    let temp = TempDir::new("state");
    let path = temp.config_path();
    write_config(&path, "[keyboard]\nhaptics_intensity = 0.75\n");
    let cfg = load_config_file(&path).expect("parse config");

    let mut state = AppState::new(cfg, MonitorLayout::default());
    assert!((state.config.keyboard.haptics_intensity - 0.75).abs() < 1e-5);
    // Domain tick must remain operational with keyboard haptics configured.
    let mut cmds = new_command_buffer();
    state.tick(
        &FrameInput {
            now_ms: 16,
            dt_secs: 1.0 / 90.0,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
}
