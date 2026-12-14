pub mod command_executor;
pub mod config_watcher;
pub mod latency;
pub mod runtime;
pub mod wrist_ui;

pub use command_executor::{CommandExecutor, subregion_byte_offset, subregion_row_pitch};
pub use config_watcher::{
    ConfigLoadError, ConfigWatcher, DEFAULT_POLL_INTERVAL, atomic_write_config, file_mtime,
    load_config_file,
};
pub use latency::{LATENCY_RING_CAPACITY, LatencySummary, LatencyTracker};
pub use runtime::{
    AppError, CliOptions, current_clock_hms, parse_cli_args, run, target_frame_interval,
    wall_clock_hms,
};
pub use wrist_ui::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer, WristUiSnapshot};
