pub mod args;
pub mod backoff;
pub mod ctrl_c;
mod device_recovery;
mod loop_helpers;
pub mod paths;
pub mod recovery;
mod session;
mod toast_queue;
mod windows_submit;

use std::sync::Arc;
use std::time::Instant;

use domain::{BatteryAlertTracker, new_command_buffer};
use platform_win::{HighResTimer, init_com_mta};
use vr_openvr::{BatteryPoller, DEFAULT_RETRY_INTERVAL, VrContext, VrError, VrEventAction};

use crate::config_watcher::ConfigWatcher;
use crate::perf_breakdown::{PerfBreakdown, PerfPhase, TickPhaseNanos, elapsed_ns};

pub use self::args::{
    AppError, CliOptions, clamp_wall_clock, cli_usage, cli_version, current_wall_clock,
    is_active_loop_mode, parse_cli_args, target_frame_interval,
};
pub use self::ctrl_c::{
    CtrlHandlerGuard, ShutdownCompleteGuard, install_ctrl_handler, is_shutdown_complete,
    is_stop_requested, mark_shutdown_complete, request_stop, reset_stop_flag,
    wait_for_shutdown_complete,
};
use self::loop_helpers::{
    FramePollInput, poll_input_and_tick, poll_monitors_and_recover, record_and_log_perf,
    sleep_for_remaining, sync_theme_if_changed,
};
pub use self::paths::{resolve_path_with_bases, resolve_runtime_path, strip_verbatim_prefix};
pub use self::recovery::{
    UI_REBUILD_BACKOFF_MS, UiRebuildBackoff, should_refresh_monitors, should_restart_wgc,
    sync_monitor_topology,
};
use self::session::RuntimeResources;
pub use self::toast_queue::{PendingToastQueue, tick_with_polled_input};
use self::windows_submit::submit_desktop_textures;

const EVENT_POLL_INTERVAL_MS: u64 = 100;

/// Runs the Phase 1 MVP VR desktop overlay application until SteamVR or a console signal requests quit.
pub fn run(opts: CliOptions) -> Result<(), AppError> {
    reset_stop_flag();
    // Drops LAST (after `res` and `_com_guard`) so `CTRL_CLOSE_EVENT` waits for full cleanup.
    let _shutdown_guard = ShutdownCompleteGuard;
    // Must stay alive for the entire run and drop after all GPU/WGC/OpenVR resources.
    let _com_guard = init_com_mta()?;
    let _ctrl_guard = install_ctrl_handler()
        .inspect_err(|err| log::error!("[ctrl] failed to install console ctrl handler: {err}"))
        .ok();

    let config_path = resolve_runtime_path(&opts.config_path, false);
    let manifest_path = resolve_runtime_path(&opts.manifest_path, true);
    let actions_path = resolve_runtime_path(&opts.actions_path, true);

    if opts.register_manifest && !manifest_path.is_file() {
        return Err(AppError::Cli(format!(
            "manifest file not found: {}",
            manifest_path.display()
        )));
    }

    let vr_ctx = match VrContext::init_with_retry(DEFAULT_RETRY_INTERVAL, None, is_stop_requested) {
        #[allow(clippy::arc_with_non_send_sync)]
        Ok(ctx) => Arc::new(ctx),
        Err(VrError::InitCancelled) if is_stop_requested() => {
            log::info!("[app] stop requested while waiting for SteamVR; exiting cleanly");
            return Ok(());
        }
        Err(err) => return Err(err.into()),
    };

    if opts.register_manifest {
        vr_ctx.register_manifest(&manifest_path, false)?;
        vr_ctx.set_application_auto_launch(vr_openvr::VR_OVERLAY_APP_KEY, true)?;
        log::info!(
            "[app] registered SteamVR manifest and enabled auto-launch: {}",
            manifest_path.display()
        );
        return Ok(());
    }

    let config_watcher = ConfigWatcher::start(&config_path);
    let (initial_cfg, initial_palette, initial_generation) = {
        let bundle = config_watcher.load_bundle();
        (bundle.config, bundle.palette, bundle.theme_generation)
    };
    let timer = HighResTimer::new()?;
    let (mut res, mut monitors, mut state) = RuntimeResources::init(
        vr_ctx,
        &actions_path,
        initial_cfg,
        initial_palette,
        initial_generation,
    )?;

    let mut battery_poller = BatteryPoller::new(initial_cfg.wrist.battery_poll_sec as u32);
    let mut battery_alerts = BatteryAlertTracker::new();
    let mut pending_toasts = PendingToastQueue::new();
    let mut cmd_buffer = new_command_buffer();
    let mut perf = opts.perf_log.then(PerfBreakdown::new_boxed);
    let start_time = Instant::now();
    let mut last_tick = start_time;
    let mut last_monitor_check = start_time;
    let mut frame_index: u64 = 0;
    let mut last_event_poll_ms: Option<u64> = None;
    let mut input_err_streak: u64 = 0;
    let mut ui_rebuild_backoff = recovery::UiRebuildBackoff::new();

    loop {
        if is_stop_requested() {
            break;
        }

        let tick_start = Instant::now();
        let now_ms = tick_start.duration_since(start_time).as_millis() as u64;
        let dt_secs = tick_start
            .duration_since(last_tick)
            .as_secs_f32()
            .clamp(0.0001, 0.25);
        last_tick = tick_start;
        frame_index = frame_index.wrapping_add(1);

        let measure = perf.is_some();
        let mut sample = TickPhaseNanos::default();
        let t_phase = measure.then(Instant::now);
        let bundle = config_watcher.load_bundle();
        let cfg = &bundle.config;
        if last_event_poll_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= EVENT_POLL_INTERVAL_MS)
        {
            last_event_poll_ms = Some(now_ms);
            if res.vr_ctx.poll_events() == VrEventAction::Quit {
                break;
            }
        }
        sync_theme_if_changed(
            &mut res,
            &mut state,
            bundle.palette,
            bundle.theme_generation,
        );
        res.capture_hub.recycle_delayed_releases(frame_index);
        res.executor.recycle_delayed_releases(frame_index);
        if let Some(t) = t_phase {
            sample.phases_ns[PerfPhase::Events as usize] = elapsed_ns(t);
        }
        let t_phase = measure.then(Instant::now);
        battery_poller.set_interval_secs(cfg.wrist.battery_poll_sec as u32);
        let polled = battery_poller.should_poll(now_ms);
        battery_poller.poll(&res.vr_ctx, now_ms);
        let batteries = battery_poller.to_frame_batteries();
        if polled {
            pending_toasts.extend(battery_alerts.evaluate_all(&batteries));
        }
        if let Some(t) = t_phase {
            sample.phases_ns[PerfPhase::Battery as usize] = elapsed_ns(t);
            sample.polled_battery = polled;
        }
        let poll = FramePollInput::new(now_ms, dt_secs, batteries);
        let (Some(clock_key), vr_input_ns, domain_ns) = poll_input_and_tick(
            &mut res,
            &mut state,
            cfg,
            poll,
            &mut pending_toasts,
            &mut input_err_streak,
            &mut cmd_buffer,
            measure,
        ) else {
            sleep_for_remaining(&timer, tick_start, &state, &cfg.performance);
            continue;
        };
        sample.phases_ns[PerfPhase::VrInput as usize] = vr_input_ns;
        sample.phases_ns[PerfPhase::Domain as usize] = domain_ns;
        let t_phase = measure.then(Instant::now);
        let exec = res.executor.execute_timed(
            &cmd_buffer,
            &state,
            &mut res.capture_hub,
            &res.overlays,
            &monitors,
            &config_watcher,
            &mut res.last_desktop_texs,
            clock_key,
            frame_index,
            &res.vr_input,
            &res.vr_ctx,
            &res.media_service,
            measure,
        );
        if let Some(t) = t_phase {
            sample.phases_ns[PerfPhase::Exec as usize] = elapsed_ns(t);
            sample.exec = exec;
            sample.cmd_count = cmd_buffer.len().min(u16::MAX as usize) as u16;
        }
        let t_phase = measure.then(Instant::now);
        res.capture_hub
            .set_all_paused(state.visible_window_count() == 0);
        let submitted = submit_desktop_textures(&mut res, &mut monitors, &mut state);
        if let Some(t) = t_phase {
            sample.phases_ns[PerfPhase::Submit as usize] = elapsed_ns(t);
            sample.submitted_windows = submitted;
        }
        let t_phase = measure.then(Instant::now);
        let polled_monitors = poll_monitors_and_recover(
            &mut res,
            &mut monitors,
            &mut state,
            &mut ui_rebuild_backoff,
            &mut last_monitor_check,
            now_ms,
        );
        if let Some(t) = t_phase {
            sample.phases_ns[PerfPhase::Monitors as usize] = elapsed_ns(t);
            sample.polled_monitors = polled_monitors;
            sample.total_ns = elapsed_ns(tick_start);
            record_and_log_perf(&mut perf, frame_index, &sample);
        }
        sleep_for_remaining(&timer, tick_start, &state, &cfg.performance);
    }

    res.shutdown();
    drop(res);
    Ok(())
}
