use std::time::{Duration, Instant};

use domain::{AppConfig, AppState, CommandBuffer, PerformanceConfig, ThemePalette, WallClockKey};
use platform_win::{HighResTimer, MonitorSnapshot};

use crate::latency::LATENCY_RING_CAPACITY;
use crate::perf_breakdown::{PerfBreakdown, TickPhaseNanos, elapsed_ns};

use super::args::{current_wall_clock, is_active_loop_mode, target_frame_interval};
use super::frame_poll_input::FramePollInput;
use super::recovery::{self, UiRebuildBackoff};
use super::session::RuntimeResources;
use super::toast_queue::{
    PendingOsRemovalQueue, PendingToastQueue, tick_with_polled_input_and_removals,
};

const MONITOR_POLL_INTERVAL: Duration = Duration::from_secs(2);

pub(super) fn sync_theme_if_changed(
    res: &mut RuntimeResources,
    state: &mut AppState,
    palette: ThemePalette,
    generation: u64,
) {
    if res.executor.sync_theme(palette, generation) {
        res.executor.set_laser_color(&res.overlays, palette.laser);
        state.wrist.dirty = true;
        state.wrist.media_dirty = true;
        state.wrist.battery_dirty = true;
        state.wrist.toast_dirty = true;
        res.executor.sync_keyboard_modifiers_for_state(state);
        if state.keyboard_visible {
            res.executor
                .redraw_keyboard_for_theme(res.capture_hub.d3d(), &res.overlays);
        }
        res.executor
            .redraw_all_desktop_bars(res.capture_hub.d3d(), &res.overlays, state);
        if state.settings.visible {
            state.settings.dirty = true;
        }
    }
}

pub(super) fn sleep_for_remaining(
    timer: &HighResTimer,
    tick_start: Instant,
    state: &AppState,
    perf: &PerformanceConfig,
) {
    let active = is_active_loop_mode(
        state.visible_window_count(),
        state.keyboard_visible,
        state.wrist.visible || state.settings.visible,
    );
    let target_interval = target_frame_interval(active, perf);
    let remaining = target_interval.saturating_sub(tick_start.elapsed());
    if let Err(err) = timer.sleep(remaining) {
        log::warn!("[timer] high-resolution sleep failed: {err}");
    }
}

pub(super) fn record_and_log_perf(
    perf: &mut Option<Box<PerfBreakdown>>,
    frame_index: u64,
    sample: &TickPhaseNanos,
) {
    let Some(tracker) = perf.as_deref_mut() else {
        return;
    };
    tracker.record(sample);
    if let Some(spike) = PerfBreakdown::format_spike(frame_index, sample) {
        log::info!("{spike}");
    }
    if frame_index.is_multiple_of(LATENCY_RING_CAPACITY as u64)
        && let Some(report) = tracker.format_report()
    {
        log::info!("{}", report.trim_end());
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn poll_input_and_tick(
    res: &mut RuntimeResources,
    state: &mut AppState,
    cfg: &AppConfig,
    poll: FramePollInput,
    pending_toasts: &mut PendingToastQueue,
    pending_os_removals: &mut PendingOsRemovalQueue,
    input_err_streak: &mut u64,
    cmd_buffer: &mut CommandBuffer,
    measure: bool,
) -> (Option<WallClockKey>, u64, u64) {
    let scope = vr_openvr::PollInputScope {
        active_hand: state.high_priority_hand(),
        high_priority_hands: state.high_priority_hands(),
        scroll_hand: state.scroll_action_hand(),
        grab_depth_hand: state.grab_depth_hand(),
        block_vr_input: cfg.input.block_vr_input,
    };
    let t_input = measure.then(Instant::now);
    let media_state = res.media_service.poll_tick_state();
    let kb_locks = platform_win::poll_keyboard_lock_states();
    let polled = res
        .vr_input
        .poll_frame_input(
            &res.vr_ctx,
            poll.now_ms,
            poll.dt_secs,
            scope,
            poll.batteries,
        )
        .map(|mut f| {
            f.keyboard_locks = kb_locks;
            f
        });
    let vr_input_ns = t_input.map_or(0, elapsed_ns);
    let t_domain = measure.then(Instant::now);
    let result = tick_with_polled_input_and_removals(
        state,
        cfg,
        polled,
        media_state,
        pending_toasts,
        pending_os_removals,
        current_wall_clock,
        cmd_buffer,
    );
    let domain_ns = t_domain.map_or(0, elapsed_ns);
    match result {
        Ok(clock_key) => {
            *input_err_streak = 0;
            (Some(clock_key), vr_input_ns, domain_ns)
        }
        Err(err) => {
            *input_err_streak = input_err_streak.saturating_add(1);
            if *input_err_streak == 1 || input_err_streak.is_multiple_of(90) {
                log::warn!("[input] poll_frame_input failed: {err}");
            }
            (None, vr_input_ns, domain_ns)
        }
    }
}

pub(super) fn poll_monitors_and_recover(
    res: &mut RuntimeResources,
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
    ui_rebuild_backoff: &mut UiRebuildBackoff,
    last_monitor_check: &mut Instant,
    now_ms: u64,
) -> bool {
    let mut active = false;
    if res.capture_hub.has_closed_monitor() || last_monitor_check.elapsed() >= MONITOR_POLL_INTERVAL
    {
        *last_monitor_check = Instant::now();
        recovery::refresh_monitors(monitors, state, res);
        active = true;
    }

    if res.capture_hub.is_device_lost() {
        recovery::recover_device(monitors, state, res);
        ui_rebuild_backoff.reset();
        active = true;
    } else if res.executor.needs_ui_texture_rebuild() && ui_rebuild_backoff.should_attempt(now_ms) {
        active = true;
        let d3d = res.capture_hub.d3d();
        res.executor.sync_keyboard_modifiers_for_state(state);
        let result = res.executor.rebuild_ui_textures(d3d, &res.overlays);
        match result {
            Ok(()) => {
                ui_rebuild_backoff.reset();
                let laser = res.executor.active_palette().laser;
                res.executor.set_laser_color(&res.overlays, laser);
                state.wrist.dirty = true;
                state.wrist.media_dirty = true;
                state.wrist.battery_dirty = true;
                state.wrist.toast_dirty = true;
                state.settings.dirty = true;
                recovery::mark_all_bars_dirty(state);
            }
            Err(err) if ui_rebuild_backoff.record_failure(now_ms) => {
                log::error!("[d3d] deferred rebuild_ui_textures failed: {err}");
            }
            Err(_) => {
                // Backoff suppresses repeated failures until the next retry window.
            }
        }
    } else if state.settings.visible
        && res.executor.settings_needs_retry()
        && ui_rebuild_backoff.should_attempt(now_ms)
    {
        state.settings.dirty = true;
        if ui_rebuild_backoff.record_failure(now_ms) {
            log::warn!("[overlay] settings texture/upload failed; retrying");
        }
        active = true;
    }
    if !res.executor.needs_ui_texture_rebuild()
        && (!state.settings.visible || !res.executor.settings_needs_retry())
    {
        ui_rebuild_backoff.reset();
    }
    active
}
