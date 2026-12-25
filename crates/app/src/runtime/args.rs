use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use domain::{PerformanceConfig, WallClockKey};
use platform_win::PlatformError;
use vr_openvr::VrError;

/// Parsed CLI options for the VR overlay application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub config_path: PathBuf,
    pub register_manifest: bool,
    pub manifest_path: PathBuf,
    pub actions_path: PathBuf,
    pub perf_log: bool,
    pub show_help: bool,
    pub show_version: bool,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            config_path: PathBuf::from("config.toml"),
            register_manifest: false,
            manifest_path: PathBuf::from("assets/manifest.vrmanifest"),
            actions_path: PathBuf::from("assets/actions.json"),
            perf_log: false,
            show_help: false,
            show_version: false,
        }
    }
}

/// Top-level runtime errors returned by [`super::run`].
#[derive(Debug)]
pub enum AppError {
    Vr(VrError),
    Platform(PlatformError),
    Cli(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vr(err) => write!(f, "OpenVR error: {err}"),
            Self::Platform(err) => write!(f, "Windows platform error: {err}"),
            Self::Cli(msg) => write!(f, "CLI error: {msg}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<VrError> for AppError {
    fn from(value: VrError) -> Self {
        Self::Vr(value)
    }
}

impl From<PlatformError> for AppError {
    fn from(value: PlatformError) -> Self {
        Self::Platform(value)
    }
}

/// Parses command-line arguments (excluding `argv[0]`).
///
/// Supported flags:
/// - `--config <path>`
/// - `--register-manifest`
/// - `--manifest <path>`
/// - `--actions <path>`
/// - `--perf-log`
/// - `--help` / `-h`
/// - `--version` / `-V`
pub fn parse_cli_args<I, S>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut opts = CliOptions::default();
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_ref() {
            "--config" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "missing value for --config".to_owned())?;
                opts.config_path = PathBuf::from(val.as_ref());
            }
            "--register-manifest" => {
                opts.register_manifest = true;
            }
            "--manifest" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "missing value for --manifest".to_owned())?;
                opts.manifest_path = PathBuf::from(val.as_ref());
            }
            "--actions" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "missing value for --actions".to_owned())?;
                opts.actions_path = PathBuf::from(val.as_ref());
            }
            "--perf-log" => opts.perf_log = true,
            "--help" | "-h" => opts.show_help = true,
            "--version" | "-V" => opts.show_version = true,
            unknown => {
                return Err(format!("unknown argument: {unknown}"));
            }
        }
    }

    Ok(opts)
}

/// Returns the command-line usage help text.
#[must_use]
pub fn cli_usage() -> &'static str {
    "Usage: FeatherOverlay [--config <path>] [--register-manifest] [--manifest <path>] [--actions <path>] [--perf-log] [--help] [--version]"
}

/// Returns the application name and package version string.
#[must_use]
pub fn cli_version() -> &'static str {
    concat!("FeatherOverlay ", env!("CARGO_PKG_VERSION"))
}

/// Returns `true` when any interactive overlay (visible desktop window, keyboard, or wrist UI)
/// is visible and the main loop should run at `input_fps` rather than `idle_fps`.
#[must_use]
pub const fn is_active_loop_mode(
    visible_desktop_windows: usize,
    keyboard_visible: bool,
    wrist_visible: bool,
) -> bool {
    visible_desktop_windows > 0 || keyboard_visible || wrist_visible
}

/// Computes the target main-loop frame interval based on whether active interaction mode is on.
///
/// Uses `cfg.input_fps` when active (e.g. 90Hz = 11.11ms) and `cfg.idle_fps`
/// when all overlays are hidden (e.g. 15Hz = 66.67ms).
#[must_use]
pub fn target_frame_interval(active: bool, cfg: &PerformanceConfig) -> Duration {
    let fps = if active {
        cfg.input_fps.max(1)
    } else {
        cfg.idle_fps.max(1)
    };
    Duration::from_nanos(1_000_000_000 / u64::from(fps))
}

/// Clamps raw local wall-clock fields into valid month/day/weekday/hour/minute ranges.
#[must_use]
pub const fn clamp_wall_clock(
    month: u16,
    day: u16,
    weekday: u16,
    hour: u16,
    minute: u16,
) -> WallClockKey {
    let m = if month < 1 {
        1
    } else if month > 12 {
        12
    } else {
        month as u8
    };
    let d = if day < 1 {
        1
    } else if day > 31 {
        31
    } else {
        day as u8
    };
    let w = if weekday > 6 { 6 } else { weekday as u8 };
    let h = if hour > 23 { 23 } else { hour as u8 };
    let mi = if minute > 59 { 59 } else { minute as u8 };
    WallClockKey::new(m, d, w, h, mi)
}

/// Returns the current OS local wall-clock key via Win32 `GetLocalTime`.
#[must_use]
pub fn current_wall_clock() -> WallClockKey {
    // SAFETY: `GetLocalTime` fills a stack-allocated `SYSTEMTIME` with no preconditions.
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    clamp_wall_clock(st.wMonth, st.wDay, st.wDayOfWeek, st.wHour, st.wMinute)
}
