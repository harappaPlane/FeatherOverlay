pub mod command_executor;
pub mod config_watcher;
pub mod latency;
pub mod logging;
pub mod perf_breakdown;
pub mod runtime;
pub mod theme_loader;
pub mod ui_bridge;

pub use command_executor::{CommandExecutor, haptic_pulse};
pub use config_watcher::{
    ConfigLoadError, ConfigWatcher, DEFAULT_POLL_INTERVAL, RuntimeBundle, atomic_write_config,
    atomic_write_config_with_blocked, file_mtime, load_config_file, load_config_with_blocked,
};
pub use latency::{LATENCY_RING_CAPACITY, LatencySummary, LatencyTracker};
pub use perf_breakdown::{
    ExecCmdBucket, ExecTiming, PERF_PHASE_COUNT, PerfBreakdown, PerfPhase, SPIKE_THRESHOLD_NS,
    TickPhaseNanos, classify_exec_cmd,
};
pub use runtime::{
    AppError, CliOptions, CtrlHandlerGuard, PendingOsRemovalQueue, PendingToastQueue,
    clamp_wall_clock, cli_usage, cli_version, current_wall_clock, drain_notification_events_with,
    install_ctrl_handler, is_active_loop_mode, is_shutdown_complete, is_stop_requested,
    mark_shutdown_complete, parse_cli_args, request_stop, reset_stop_flag, resolve_path_with_bases,
    resolve_runtime_path, run, should_refresh_monitors, should_restart_wgc, strip_verbatim_prefix,
    sync_monitor_topology, target_frame_interval, tick_with_polled_input,
    tick_with_polled_input_and_removals, wait_for_shutdown_complete,
};
pub use theme_loader::{ThemeCatalog, ThemeLoadError, load_themes_file, parse_themes_toml};
pub use ui_bridge::{
    ThemeSyncDiff, UiBridge, rgba_pm_to_bgra_region, subregion_byte_offset, subregion_row_pitch,
    ui_submit_bit,
};
