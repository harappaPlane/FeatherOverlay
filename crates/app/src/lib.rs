pub mod command_executor;
pub mod config_watcher;
pub mod desktop_bar_ui;
pub mod latency;
pub mod runtime;
pub mod theme_loader;
pub mod ui_bridge;
pub mod wrist_ui;

pub use command_executor::CommandExecutor;
pub use config_watcher::{
    ConfigLoadError, ConfigWatcher, DEFAULT_POLL_INTERVAL, RuntimeBundle, atomic_write_config,
    file_mtime, load_config_file,
};
pub use desktop_bar_ui::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarRenderer, DesktopBarSnapshot,
};
pub use latency::{LATENCY_RING_CAPACITY, LatencySummary, LatencyTracker};
pub use runtime::{
    AppError, CliOptions, CtrlHandlerGuard, clamp_hms, cli_usage, cli_version, current_clock_hms,
    install_ctrl_handler, is_active_loop_mode, is_shutdown_complete, is_stop_requested,
    mark_shutdown_complete, parse_cli_args, request_stop, reset_stop_flag, resolve_path_with_bases,
    resolve_runtime_path, run, should_refresh_monitors, should_restart_wgc, strip_verbatim_prefix,
    sync_monitor_topology, target_frame_interval, wait_for_shutdown_complete,
};
pub use theme_loader::{ThemeCatalog, ThemeLoadError, load_themes_file, parse_themes_toml};
pub use ui_bridge::{UiBridge, rgba_pm_to_bgra_region, subregion_byte_offset, subregion_row_pitch};
pub use wrist_ui::{
    WRIST_CLOCK_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer, WristUiSnapshot,
};
