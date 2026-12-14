use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use app::{
    CliOptions, is_active_loop_mode, parse_cli_args, subregion_byte_offset, subregion_row_pitch,
    target_frame_interval, wall_clock_hms,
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

#[test]
fn is_active_loop_mode_covers_all_eight_visibility_combinations() {
    let perf = PerformanceConfig {
        input_fps: 90,
        capture_fps: 30,
        idle_fps: 15,
    };

    for desktop in [false, true] {
        for keyboard in [false, true] {
            for wrist in [false, true] {
                let expected = desktop || keyboard || wrist;
                let active = is_active_loop_mode(desktop, keyboard, wrist);
                assert_eq!(
                    active, expected,
                    "unexpected mode for (desktop={desktop}, keyboard={keyboard}, wrist={wrist})"
                );
                let expected_fps = if expected { 90 } else { 15 };
                assert_eq!(
                    target_frame_interval(active, &perf),
                    Duration::from_nanos(1_000_000_000 / expected_fps)
                );
            }
        }
    }

    // Explicitly verify desktop hidden + wrist visible maintains 90Hz input_fps.
    assert!(is_active_loop_mode(false, false, true));
    assert_eq!(
        target_frame_interval(is_active_loop_mode(false, false, true), &perf),
        Duration::from_nanos(1_000_000_000 / 90)
    );
    assert!(!is_active_loop_mode(false, false, false));
}

fn extract_pe_rsrc_section(pe: &[u8]) -> &[u8] {
    assert!(pe.len() >= 0x40 && &pe[0..2] == b"MZ", "valid DOS header");
    let pe_off = u32::from_le_bytes(pe[0x3c..0x40].try_into().expect("e_lfanew")) as usize;
    assert_eq!(&pe[pe_off..pe_off + 4], b"PE\0\0", "valid PE signature");

    let coff = pe_off + 4;
    let num_sections = u16::from_le_bytes(pe[coff + 2..coff + 4].try_into().unwrap()) as usize;
    let opt_hdr_size = u16::from_le_bytes(pe[coff + 16..coff + 18].try_into().unwrap()) as usize;
    let sec_table = coff + 20 + opt_hdr_size;

    for i in 0..num_sections {
        let entry = sec_table + i * 40;
        let name = &pe[entry..entry + 8];
        if name == b".rsrc\0\0\0" {
            let raw_size =
                u32::from_le_bytes(pe[entry + 16..entry + 20].try_into().unwrap()) as usize;
            let raw_ptr =
                u32::from_le_bytes(pe[entry + 20..entry + 24].try_into().unwrap()) as usize;
            return &pe[raw_ptr..raw_ptr + raw_size];
        }
    }
    panic!("PE binary is missing a .rsrc section for the embedded manifest");
}

#[test]
fn vr_overlay_exe_embeds_manifest_in_pe_resource_section() {
    let exe_path = PathBuf::from(env!("CARGO_BIN_EXE_vr-overlay"));
    let exe_bytes = fs::read(&exe_path).expect("read compiled vr-overlay.exe");
    let rsrc = extract_pe_rsrc_section(&exe_bytes);

    let start_tag = b"<assembly";
    let end_tag = b"</assembly>";
    let start = rsrc
        .windows(start_tag.len())
        .position(|w| w == start_tag)
        .expect("embedded XML <assembly> manifest must exist inside PE .rsrc section");
    let rel_end = rsrc[start..]
        .windows(end_tag.len())
        .position(|w| w == end_tag)
        .expect("embedded XML manifest must close with </assembly>");
    let xml = std::str::from_utf8(&rsrc[start..start + rel_end + end_tag.len()])
        .expect("embedded manifest XML must be valid UTF-8");

    assert!(
        xml.contains("PerMonitorV2"),
        "embedded manifest must declare PerMonitorV2 DPI awareness"
    );
    assert!(
        xml.contains(r#"level="asInvoker""#),
        "embedded manifest must declare level=\"asInvoker\""
    );
    assert!(
        !xml.contains(r#"uiAccess="true""#),
        "embedded manifest must NOT contain uiAccess=\"true\""
    );
}
