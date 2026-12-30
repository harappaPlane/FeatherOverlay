use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use app::config_watcher::DEFAULT_POLL_INTERVAL;
use app::load_themes_file;
use domain::{Rgba8, ThemeName, UiConfig};
use vr_openvr::overlay::laser::{
    generate_laser_beam_rgba_colored, generate_laser_dot_rgba_colored,
};

const THEME_NAMES: [&str; 4] = ["charcoal", "paper", "stone", "midnight"];

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .expect("crates directory")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn assert_halo_free_rgba(buf: &[u8], laser: Rgba8) {
    assert_eq!(buf.len() % 4, 0, "RGBA buffer must be pixel-aligned");
    let expected = [laser.r(), laser.g(), laser.b(), 0];
    let mut transparent_pixels = 0usize;
    for pixel in buf.as_chunks::<4>().0 {
        if pixel[3] == 0 {
            assert_eq!(
                *pixel, expected,
                "transparent pixels must retain laser RGB to avoid dark bilinear halos"
            );
            transparent_pixels += 1;
        }
    }
    assert!(
        transparent_pixels > 0,
        "laser texture must contain transparent pixels for the halo-free check"
    );
}

#[test]
fn four_themes_have_distinct_laser_colors_and_halo_free_textures() {
    let catalog = load_themes_file(&workspace_root().join("themes.toml"))
        .expect("workspace themes.toml must load");
    let mut resolved_lasers = Vec::with_capacity(THEME_NAMES.len());

    for theme_name in THEME_NAMES {
        let ui = UiConfig {
            theme: ThemeName::from(theme_name).expect("valid theme name"),
            ..UiConfig::default()
        };
        let laser = catalog.resolve(&ui).laser;

        let beam = generate_laser_beam_rgba_colored(2, 16, laser);
        assert_eq!(beam.len(), 2 * 16 * 4, "beam dimensions for {theme_name}");
        assert_halo_free_rgba(&beam, laser);

        let dot = generate_laser_dot_rgba_colored(32, laser);
        assert_eq!(dot.len(), 32 * 32 * 4, "dot dimensions for {theme_name}");
        assert_halo_free_rgba(&dot, laser);

        resolved_lasers.push((theme_name, laser));
    }

    for i in 0..resolved_lasers.len() {
        for j in (i + 1)..resolved_lasers.len() {
            let (left_name, left_color) = resolved_lasers[i];
            let (right_name, right_color) = resolved_lasers[j];
            assert_ne!(
                left_color, right_color,
                "themes {left_name} and {right_name} must resolve distinct laser colors"
            );
        }
    }

    assert_eq!(DEFAULT_POLL_INTERVAL, Duration::from_secs(1));
}

#[test]
fn third_party_notices_and_distribution_assets_are_complete() {
    let root = workspace_root();
    let notices = fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md"))
        .expect("workspace THIRD_PARTY_NOTICES.md must be readable");

    for required in [
        "OpenVR",
        "BSD",
        "Sora",
        "OFL-Sora.txt",
        "IBM Plex Sans JP",
        "OFL-IBMPlexSansJP.txt",
        "Tabler Icons",
        "MIT",
        "arc-swap",
        "arrayvec",
        "fontdue",
        "glam",
        "libloading",
        "serde",
        "tiny-skia",
        "toml",
        "windows",
    ] {
        assert!(
            notices.contains(required),
            "THIRD_PARTY_NOTICES.md missing required entry `{required}`"
        );
    }

    for relative_path in [
        "themes.toml",
        "config.example.toml",
        "THIRD_PARTY_NOTICES.md",
        "assets/manifest.vrmanifest",
        "assets/actions.json",
        "assets/bindings_knuckles.json",
        "assets/bindings_oculus_touch.json",
        "assets/bindings_vive_controller.json",
        "assets/fonts/Sora-Light.ttf",
        "assets/fonts/IBMPlexSansJP-Regular.ttf",
        "assets/fonts/IBMPlexSansJP-Medium.ttf",
        "assets/fonts/OFL-Sora.txt",
        "assets/fonts/OFL-IBMPlexSansJP.txt",
    ] {
        let path = root.join(relative_path);
        let metadata = fs::metadata(&path).unwrap_or_else(|err| {
            panic!("required distribution asset `{relative_path}` is missing or unreadable: {err}")
        });
        assert!(
            metadata.is_file(),
            "required distribution asset `{relative_path}` must be a regular file"
        );
        assert!(
            metadata.len() > 0,
            "required distribution asset `{relative_path}` must be non-empty"
        );
    }
}
