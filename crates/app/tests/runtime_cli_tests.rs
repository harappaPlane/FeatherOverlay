use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use app::{
    CliOptions, parse_cli_args, subregion_byte_offset, subregion_row_pitch, target_frame_interval,
    wall_clock_hms,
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
fn app_manifest_declares_per_monitor_v2_and_as_invoker_without_ui_access() {
    let manifest_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("app.manifest");
    let xml = fs::read_to_string(&manifest_path).expect("read crates/app/app.manifest");

    assert!(
        xml.contains("PerMonitorV2"),
        "app.manifest must declare PerMonitorV2 DPI awareness"
    );
    assert!(
        xml.contains(r#"level="asInvoker""#),
        "app.manifest must specify requestedExecutionLevel level=\"asInvoker\""
    );
    assert!(
        !xml.contains(r#"uiAccess="true""#),
        "app.manifest must NOT enable uiAccess=\"true\""
    );
}

#[test]
fn wall_clock_and_subregion_helpers() {
    // 1 day + 13h 45m 09s -> (13, 45, 9)
    let dur = Duration::from_secs(86_400 + 13 * 3600 + 45 * 60 + 9);
    assert_eq!(wall_clock_hms(dur), (13, 45, 9));

    assert_eq!(subregion_row_pitch(1024), 4096);
    assert_eq!(subregion_byte_offset(10, 2, 1024), (2 * 1024 + 10) * 4);
}
