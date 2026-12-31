use std::time::Instant;

use domain::{BatteryAlertTracker, ThemePalette, new_command_buffer};
use platform_win::init_com_mta;
use vr_openvr::{BatteryPoller, VrEventAction};

use crate::perf_breakdown::{PerfBreakdown, PerfPhase, TickPhaseNanos, elapsed_ns};

use super::args::{AppError, CliOptions};
use super::ctrl_c::{
    ShutdownCompleteGuard, install_ctrl_handler, is_stop_requested, reset_stop_flag,
};
use super::frame_ops::{record_and_log_perf, sleep_for_remaining, sync_theme_if_changed};
use super::monitor_recovery::poll_monitors_and_recover;
use super::notif_sync::{drain_notification_events, sync_notification_filter};
use super::recovery;
use super::startup::{self, Startup};
use super::tick_input::{FramePollInput, poll_input_and_tick};
use super::toast_queue::{PendingOsRemovalQueue, PendingToastQueue};
use super::windows_submit::submit_desktop_textures;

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

    let Some(Startup {
        config_watcher,
        timer,
        mut res,
        mut monitors,
        mut state,
        initial_cfg,
    }) = startup::prepare(&opts)?
    else {
        return Ok(());
    };

    let mut battery_poller = BatteryPoller::new(initial_cfg.wrist.battery_poll_sec as u32);
    let mut battery_alerts = BatteryAlertTracker::new();
    let mut pending_toasts = PendingToastQueue::new();
    let mut pending_os_removals = PendingOsRemovalQueue::new();
    let mut cmd_buffer = new_command_buffer();
    let mut perf = opts.perf_log.then(PerfBreakdown::new_boxed);
    let start_time = Instant::now();
    let mut last_tick = start_time;
    let mut last_monitor_check = start_time;
    let mut frame_index: u64 = 0;
    let mut last_event_poll_ms: Option<u64> = None;
    let mut input_err_streak: u64 = 0;
    let mut ui_rebuild_backoff = recovery::UiRebuildBackoff::new();
    let mut last_notif_gen: Option<u64> = None;
    let mut last_theme_gen;

    {
        let bundle = config_watcher.load_bundle();
        sync_notification_filter(&res, &bundle, &mut last_notif_gen);
        last_theme_gen = bundle.theme_generation;
    }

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
        sync_notification_filter(&res, &bundle, &mut last_notif_gen);
        if last_event_poll_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= EVENT_POLL_INTERVAL_MS)
        {
            last_event_poll_ms = Some(now_ms);
            if res.vr_ctx.poll_events() == VrEventAction::Quit {
                break;
            }
        }
        let preview_palette = if bundle.theme_generation != last_theme_gen {
            bundle.palette
        } else {
            ThemePalette::resolve(&bundle.active_theme_spec, &state.effective_config().ui)
        };
        last_theme_gen = bundle.theme_generation;
        sync_theme_if_changed(
            &mut res,
            &mut state,
            preview_palette,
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
        drain_notification_events(
            &res.notification_service,
            &mut pending_toasts,
            &mut pending_os_removals,
        );
        let swatch_count = bundle
            .theme_swatches
            .len()
            .min(crate::command_executor::MAX_SETTINGS_SWATCHES);
        state.sync_settings_counts(swatch_count, bundle.blocked_apps.len());
        let poll = FramePollInput::new(now_ms, dt_secs, batteries);
        let (Some(clock_key), vr_input_ns, domain_ns) = poll_input_and_tick(
            &mut res,
            &mut state,
            cfg,
            poll,
            &mut pending_toasts,
            &mut pending_os_removals,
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
            now_ms,
            &res.vr_input,
            &res.vr_ctx,
            &res.media_service,
            &res.notification_service,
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
