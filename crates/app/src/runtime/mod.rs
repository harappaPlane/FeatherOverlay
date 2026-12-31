pub mod args;
pub mod backoff;
pub mod ctrl_c;
mod device_recovery;
mod frame_ops;
mod monitor_recovery;
mod notif_sync;
pub mod paths;
pub mod recovery;
mod run;
mod session;
mod startup;
mod tick_input;
mod toast_queue;
mod windows_submit;

pub use self::args::{
    AppError, CliOptions, clamp_wall_clock, cli_usage, cli_version, current_wall_clock,
    is_active_loop_mode, parse_cli_args, target_frame_interval,
};
pub use self::ctrl_c::{
    CtrlHandlerGuard, ShutdownCompleteGuard, install_ctrl_handler, is_shutdown_complete,
    is_stop_requested, mark_shutdown_complete, request_stop, reset_stop_flag,
    wait_for_shutdown_complete,
};
pub use self::notif_sync::drain_notification_events_with;
pub use self::paths::{resolve_path_with_bases, resolve_runtime_path, strip_verbatim_prefix};
pub use self::recovery::{
    UI_REBUILD_BACKOFF_MS, UiRebuildBackoff, should_refresh_monitors, should_restart_wgc,
    sync_monitor_topology,
};
pub use self::run::run;
pub use self::toast_queue::{
    PendingOsRemovalQueue, PendingToastQueue, tick_with_polled_input,
    tick_with_polled_input_and_removals,
};
