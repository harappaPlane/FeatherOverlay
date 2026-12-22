use std::path::PathBuf;
use std::time::Duration;

use app::{
    CliOptions, cli_usage, cli_version, is_active_loop_mode, parse_cli_args, subregion_byte_offset,
    subregion_row_pitch, target_frame_interval,
};
use domain::PerformanceConfig;

#[test]
fn target_frame_interval_switches_between_input_and_idle_fps() {
    let perf = PerformanceConfig {
        input_fps: 90,
        capture_fps: 30,
        idle_fps: 15,
    };

    let active = target_frame_interval(true, &perf);
    assert_eq!(active, Duration::from_nanos(1_000_000_000 / 90));

    let idle = target_frame_interval(false, &perf);
    assert_eq!(idle, Duration::from_nanos(1_000_000_000 / 15));

    // Zero FPS is safely clamped to 1 FPS rather than dividing by zero.
    let zero = PerformanceConfig {
        input_fps: 0,
        capture_fps: 30,
        idle_fps: 0,
    };
    assert_eq!(target_frame_interval(true, &zero), Duration::from_secs(1));
    assert_eq!(target_frame_interval(false, &zero), Duration::from_secs(1));
}

#[test]
fn cli_args_parsing_valid_and_invalid_cases() {
    let defaults = parse_cli_args(Vec::<&str>::new()).expect("empty args");
    assert_eq!(defaults, CliOptions::default());

    let parsed = parse_cli_args([
        "--config",
        "custom/my.toml",
        "--register-manifest",
        "--manifest",
        "custom/app.vrmanifest",
        "--actions",
        "custom/actions.json",
    ])
    .expect("valid flags");
    assert_eq!(parsed.config_path, PathBuf::from("custom/my.toml"));
    assert!(parsed.register_manifest);
    assert_eq!(parsed.manifest_path, PathBuf::from("custom/app.vrmanifest"));
    assert_eq!(parsed.actions_path, PathBuf::from("custom/actions.json"));

    assert!(parse_cli_args(["--unknown-flag"]).is_err());
    assert!(parse_cli_args(["--config"]).is_err());
    assert!(parse_cli_args(["--manifest"]).is_err());
    assert!(parse_cli_args(["--actions"]).is_err());
}

#[test]
fn cli_defaults_usage_and_version_helpers() {
    let defaults = CliOptions::default();
    assert_eq!(defaults.config_path, PathBuf::from("config.toml"));
    assert!(!defaults.register_manifest);
    assert_eq!(
        defaults.manifest_path,
        PathBuf::from("assets/manifest.vrmanifest")
    );
    assert_eq!(defaults.actions_path, PathBuf::from("assets/actions.json"));
    assert!(!defaults.perf_log);
    assert!(!defaults.show_help);
    assert!(!defaults.show_version);

    let usage = cli_usage();
    for needle in [
        "--config",
        "--register-manifest",
        "--manifest",
        "--actions",
        "--perf-log",
        "--help",
        "--version",
    ] {
        assert!(
            usage.contains(needle),
            "cli_usage() must document {needle}: {usage}"
        );
    }

    let version = cli_version();
    assert!(!version.trim().is_empty());
    assert!(
        version.contains(env!("CARGO_PKG_VERSION")),
        "cli_version() must include package version: {version}"
    );
}

#[test]
fn cli_help_version_and_perf_log_flags_parse() {
    for flag in ["--help", "-h"] {
        let opts = parse_cli_args([flag]).expect("help flag must parse");
        assert!(opts.show_help, "{flag} must set show_help");
        assert!(!opts.show_version, "{flag} must not set show_version");
        assert!(!opts.perf_log, "{flag} must not set perf_log");
        assert!(!opts.register_manifest);
    }
    for flag in ["--version", "-V"] {
        let opts = parse_cli_args([flag]).expect("version flag must parse");
        assert!(opts.show_version, "{flag} must set show_version");
        assert!(!opts.show_help, "{flag} must not set show_help");
        assert!(!opts.perf_log, "{flag} must not set perf_log");
    }
    let perf = parse_cli_args(["--perf-log"]).expect("--perf-log must parse");
    assert!(perf.perf_log);
    assert!(!perf.show_help);
    assert!(!perf.show_version);

    let perf_with_config = parse_cli_args(["--perf-log", "--config", "x.toml"])
        .expect("--perf-log with other options must parse");
    assert!(perf_with_config.perf_log);
    assert_eq!(perf_with_config.config_path, PathBuf::from("x.toml"));
}

#[test]
fn subregion_helpers() {
    assert_eq!(subregion_row_pitch(1024), 4096);
    assert_eq!(subregion_byte_offset(10, 2, 1024), (2 * 1024 + 10) * 4);
}

#[test]
fn is_active_loop_mode_covers_zero_and_multiple_windows_with_ui_visibility() {
    let perf = PerformanceConfig {
        input_fps: 90,
        capture_fps: 30,
        idle_fps: 15,
    };

    for visible_windows in [0_usize, 1, 2, 8] {
        for keyboard in [false, true] {
            for wrist in [false, true] {
                let expected = visible_windows > 0 || keyboard || wrist;
                let active = is_active_loop_mode(visible_windows, keyboard, wrist);
                assert_eq!(
                    active, expected,
                    "unexpected mode for (windows={visible_windows}, keyboard={keyboard}, wrist={wrist})"
                );
                let expected_fps = if expected { 90 } else { 15 };
                assert_eq!(
                    target_frame_interval(active, &perf),
                    Duration::from_nanos(1_000_000_000 / expected_fps)
                );
            }
        }
    }

    // 0-window idle with keyboard and wrist hidden uses idle_fps (15Hz).
    assert!(!is_active_loop_mode(0, false, false));
    assert_eq!(
        target_frame_interval(is_active_loop_mode(0, false, false), &perf),
        Duration::from_nanos(1_000_000_000 / 15)
    );
    // 0 windows + wrist visible maintains 90Hz input_fps.
    assert!(is_active_loop_mode(0, false, true));
    assert_eq!(
        target_frame_interval(is_active_loop_mode(0, false, true), &perf),
        Duration::from_nanos(1_000_000_000 / 90)
    );
}
