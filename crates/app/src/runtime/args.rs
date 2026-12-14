use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use domain::PerformanceConfig;
use platform_win::PlatformError;
use vr_openvr::VrError;

/// Parsed CLI options for the VR overlay application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub config_path: PathBuf,
    pub register_manifest: bool,
    pub manifest_path: PathBuf,
    pub actions_path: PathBuf,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            config_path: PathBuf::from("config.toml"),
            register_manifest: false,
            manifest_path: PathBuf::from("assets/manifest.vrmanifest"),
            actions_path: PathBuf::from("assets/actions.json"),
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
            unknown => {
                return Err(format!("unknown argument: {unknown}"));
            }
        }
    }

    Ok(opts)
}

/// Computes the target main-loop frame interval based on desktop overlay visibility.
///
/// Uses `cfg.input_fps` when visible (e.g. 90Hz = 11.11ms) and `cfg.idle_fps`
/// when hidden (e.g. 15Hz = 66.67ms).
#[must_use]
pub fn target_frame_interval(desktop_visible: bool, cfg: &PerformanceConfig) -> Duration {
    let fps = if desktop_visible {
        cfg.input_fps.max(1)
    } else {
        cfg.idle_fps.max(1)
    };
    Duration::from_nanos(1_000_000_000 / u64::from(fps))
}

/// Converts a duration since UNIX epoch into `(hours, minutes, seconds)` in `0..24 / 0..60 / 0..60`.
#[must_use]
pub const fn wall_clock_hms(since_epoch: Duration) -> (u8, u8, u8) {
    let total_secs = since_epoch.as_secs();
    let hours = ((total_secs / 3600) % 24) as u8;
    let minutes = ((total_secs / 60) % 60) as u8;
    let seconds = (total_secs % 60) as u8;
    (hours, minutes, seconds)
}

/// Returns the current wall-clock `(hours, minutes, seconds)` (UTC).
#[must_use]
pub fn current_clock_hms() -> (u8, u8, u8) {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    wall_clock_hms(dur)
}
