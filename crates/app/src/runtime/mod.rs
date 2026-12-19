pub mod args;
pub mod ctrl_c;
pub mod paths;
pub mod recovery;
mod session;

use std::sync::Arc;
use std::time::{Duration, Instant};

use domain::{AppState, OverlayId, PerformanceConfig, new_command_buffer};
use platform_win::{HighResTimer, init_com_mta};
use vr_openvr::{BatteryPoller, DEFAULT_RETRY_INTERVAL, VrContext, VrError, VrEventAction};

use crate::config_watcher::ConfigWatcher;
use crate::latency::{LATENCY_RING_CAPACITY, LatencyTracker};

pub use self::args::{
    AppError, CliOptions, clamp_hms, current_clock_hms, is_active_loop_mode, parse_cli_args,
    target_frame_interval, wall_clock_hms,
};
pub use self::ctrl_c::{
    CtrlHandlerGuard, ShutdownCompleteGuard, install_ctrl_handler, is_shutdown_complete,
    is_stop_requested, mark_shutdown_complete, request_stop, reset_stop_flag,
    wait_for_shutdown_complete,
};
pub use self::paths::{resolve_path_with_bases, resolve_runtime_path, strip_verbatim_prefix};
pub use self::recovery::{
    UI_REBUILD_BACKOFF_MS, UiRebuildBackoff, should_refresh_monitors, should_restart_wgc,
    sync_monitor_topology,
};
use self::session::RuntimeResources;

const MONITOR_POLL_INTERVAL: Duration = Duration::from_secs(2);

/// Runs the Phase 1 MVP VR desktop overlay application until SteamVR or a console signal requests quit.
pub fn run(opts: CliOptions) -> Result<(), AppError> {
    reset_stop_flag();
    // Drops LAST (after `res` and `_com_guard`) so `CTRL_CLOSE_EVENT` waits for full cleanup.
    let _shutdown_guard = ShutdownCompleteGuard;
    // Must stay alive for the entire run and drop after all GPU/WGC/OpenVR resources.
    let _com_guard = init_com_mta()?;
    let _ctrl_guard = match install_ctrl_handler() {
        Ok(guard) => Some(guard),
        Err(err) => {
            eprintln!("[ctrl] failed to install console ctrl handler: {err}");
            None
        }
    };

    let config_path = resolve_runtime_path(&opts.config_path, false);
    let manifest_path = resolve_runtime_path(&opts.manifest_path, true);
    let actions_path = resolve_runtime_path(&opts.actions_path, true);

    let vr_ctx = match VrContext::init_with_retry(DEFAULT_RETRY_INTERVAL, None, is_stop_requested) {
        #[allow(clippy::arc_with_non_send_sync)]
        Ok(ctx) => Arc::new(ctx),
        Err(VrError::InitCancelled) if is_stop_requested() => {
            eprintln!("[app] stop requested while waiting for SteamVR; exiting cleanly");
            return Ok(());
        }
        Err(err) => return Err(err.into()),
    };

    if opts.register_manifest {
        vr_ctx.register_manifest(&manifest_path, false)?;
        vr_ctx.set_application_auto_launch(vr_openvr::VR_OVERLAY_APP_KEY, true)?;
        eprintln!(
            "[app] registered SteamVR manifest and enabled auto-launch: {}",
            manifest_path.display()
        );
        return Ok(());
    }

    let config_watcher = ConfigWatcher::start(&config_path);
    let initial_cfg = **config_watcher.load();
    let timer = HighResTimer::new()?;
    let (mut res, mut monitors, mut state) =
        RuntimeResources::init(vr_ctx, &actions_path, initial_cfg)?;

    let mut battery_poller = BatteryPoller::new(initial_cfg.wrist.battery_poll_sec as u32);
    let mut cmd_buffer = new_command_buffer();
    let mut latency = LatencyTracker::new();
    let start_time = Instant::now();
    let mut last_tick = start_time;
    let mut last_monitor_check = start_time;
    let mut frame_index: u64 = 0;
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

        let cfg = config_watcher.load();
        if res.vr_ctx.poll_events() == VrEventAction::Quit {
            break;
        }

        res.capturer.recycle_delayed_releases(frame_index);
        res.capturer.set_capture_fps(cfg.performance.capture_fps);
        battery_poller.set_interval_secs(cfg.wrist.battery_poll_sec as u32);
        battery_poller.poll(&res.vr_ctx, now_ms);
        let batteries = battery_poller.to_frame_batteries();

        let frame_input = match res.vr_input.poll_frame_input(
            &res.vr_ctx,
            now_ms,
            dt_secs,
            state.is_high_priority_active(),
            batteries,
        ) {
            Ok(fi) => {
                input_err_streak = 0;
                fi
            }
            Err(err) => {
                input_err_streak = input_err_streak.saturating_add(1);
                if input_err_streak == 1 || input_err_streak.is_multiple_of(90) {
                    eprintln!("[input] poll_frame_input failed: {err}");
                }
                sleep_for_remaining(&timer, tick_start, &state, &cfg.performance);
                continue;
            }
        };

        let pre_hms = if state.wrist.visible {
            Some(current_clock_hms())
        } else {
            None
        };
        let pre_sec =
            pre_hms.map(|(h, m, s)| u64::from(h) * 3600 + u64::from(m) * 60 + u64::from(s));
        state.tick_with_clock(&frame_input, &cfg, pre_sec, &mut cmd_buffer);
        let clock_hms = match pre_hms {
            Some(hms) => hms,
            None if state.wrist.visible => {
                let hms = current_clock_hms();
                state.wrist.last_clock_sec =
                    Some(u64::from(hms.0) * 3600 + u64::from(hms.1) * 60 + u64::from(hms.2));
                hms
            }
            None => (0, 0, 0),
        };
        res.executor.execute(
            &cmd_buffer,
            &state,
            &mut res.capturer,
            &res.overlays,
            &monitors,
            &config_watcher,
            &mut res.last_desktop_tex,
            clock_hms,
        );

        res.capturer.set_paused(!state.is_desktop_visible());

        if state.is_desktop_visible()
            && let Some(tex) = res.capturer.try_acquire_latest_texture()
        {
            let last_size = res.last_desktop_tex.as_ref().map(|p| p.size());
            let resized = recovery::frame_size_changed(last_size, &monitors, &state, tex.size());
            // SAFETY: `tex` holds an `Arc<TripleBufferSlot>` kept alive in `res.last_desktop_tex` on success.
            match unsafe {
                res.overlays
                    .submit_d3d11_texture(OverlayId::Desktop, tex.raw_ptr())
            } {
                Ok(()) => {
                    res.last_desktop_tex = Some(tex);
                    if resized {
                        recovery::sync_monitors_on_resize(&mut monitors, &mut state);
                    }
                }
                Err(err) => {
                    eprintln!("[overlay] submit_d3d11_texture(Desktop) failed: {err}");
                    let _ = res.overlays.clear_texture(OverlayId::Desktop);
                    res.last_desktop_tex = None;
                }
            }
        }

        if res.capturer.is_monitor_closed() || last_monitor_check.elapsed() >= MONITOR_POLL_INTERVAL
        {
            last_monitor_check = Instant::now();
            recovery::refresh_monitors(&mut monitors, &mut state, &mut res);
        }

        if res.capturer.is_device_lost() {
            recovery::recover_device(&monitors, &state, &mut res);
            ui_rebuild_backoff.reset();
        } else if res.executor.needs_ui_texture_rebuild()
            && ui_rebuild_backoff.should_attempt(now_ms)
        {
            let d3d = res.capturer.d3d();
            let result = res.executor.rebuild_ui_textures(d3d, &res.overlays);
            match result {
                Ok(()) => ui_rebuild_backoff.reset(),
                Err(err) if ui_rebuild_backoff.record_failure(now_ms) => {
                    eprintln!("[d3d] deferred rebuild_ui_textures failed: {err}");
                }
                Err(_) => {}
            }
        }

        record_and_log_latency(&mut latency, frame_index, tick_start.elapsed());
        sleep_for_remaining(&timer, tick_start, &state, &cfg.performance);
    }

    res.shutdown();
    drop(res);
    Ok(())
}

fn sleep_for_remaining(
    timer: &HighResTimer,
    tick_start: Instant,
    state: &AppState,
    perf: &PerformanceConfig,
) {
    let active = is_active_loop_mode(
        state.is_desktop_visible(),
        state.keyboard_visible,
        state.wrist.visible,
    );
    let target_interval = target_frame_interval(active, perf);
    let remaining = target_interval.saturating_sub(tick_start.elapsed());
    let _ = timer.sleep(remaining);
}

fn record_and_log_latency(latency: &mut LatencyTracker, frame_index: u64, elapsed: Duration) {
    latency.record(elapsed);
    if frame_index.is_multiple_of(LATENCY_RING_CAPACITY as u64)
        && let Some(summary) = latency.summary()
    {
        eprintln!(
            "[perf] tick latency (n={}): P50={:.1}us P95={:.1}us P99={:.1}us max={:.1}us",
            summary.sample_count, summary.p50_us, summary.p95_us, summary.p99_us, summary.max_us
        );
    }
}
