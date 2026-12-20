use std::time::{Duration, Instant};

use domain::{
    AppConfig, AppState, CommandBuffer, DeviceBattery, MAX_TRACKED_DEVICES, OverlayId,
    PerformanceConfig,
};
use platform_win::{HighResTimer, MonitorSnapshot};

use crate::latency::{LATENCY_RING_CAPACITY, LatencyTracker};

use super::args::{current_clock_hms, is_active_loop_mode, target_frame_interval};
use super::recovery::{self, UiRebuildBackoff};
use super::session::RuntimeResources;

const MONITOR_POLL_INTERVAL: Duration = Duration::from_secs(2);

pub(super) fn sleep_for_remaining(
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

pub(super) fn record_and_log_latency(
    latency: &mut LatencyTracker,
    frame_index: u64,
    elapsed: Duration,
    perf_log: bool,
) {
    latency.record(elapsed);
    if perf_log
        && frame_index.is_multiple_of(LATENCY_RING_CAPACITY as u64)
        && let Some(summary) = latency.summary()
    {
        eprintln!(
            "[perf] tick latency (n={}): P50={:.1}us P95={:.1}us P99={:.1}us max={:.1}us",
            summary.sample_count, summary.p50_us, summary.p95_us, summary.p99_us, summary.max_us
        );
    }
}

pub(super) struct FramePollInput {
    pub now_ms: u64,
    pub dt_secs: f32,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

pub(super) fn poll_input_and_tick(
    res: &mut RuntimeResources,
    state: &mut AppState,
    cfg: &AppConfig,
    poll: FramePollInput,
    input_err_streak: &mut u64,
    cmd_buffer: &mut CommandBuffer,
) -> Option<(u8, u8, u8)> {
    let frame_input = match res.vr_input.poll_frame_input(
        &res.vr_ctx,
        poll.now_ms,
        poll.dt_secs,
        state.high_priority_hand(),
        state.scroll_action_hand(),
        poll.batteries,
    ) {
        Ok(fi) => {
            *input_err_streak = 0;
            fi
        }
        Err(err) => {
            *input_err_streak = input_err_streak.saturating_add(1);
            if *input_err_streak == 1 || input_err_streak.is_multiple_of(90) {
                eprintln!("[input] poll_frame_input failed: {err}");
            }
            return None;
        }
    };

    let pre_hms = if state.wrist.visible {
        Some(current_clock_hms())
    } else {
        None
    };
    let pre_sec = pre_hms.map(|(h, m, s)| u64::from(h) * 3600 + u64::from(m) * 60 + u64::from(s));
    state.tick_with_clock(&frame_input, cfg, pre_sec, cmd_buffer);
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
    Some(clock_hms)
}

pub(super) fn submit_desktop_texture(
    res: &mut RuntimeResources,
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
) {
    if state.is_desktop_visible()
        && let Some(tex) = res.capturer.try_acquire_latest_texture()
    {
        let last_size = res.last_desktop_tex.as_ref().map(|p| p.size());
        let resized = recovery::frame_size_changed(last_size, monitors, state, tex.size());
        // SAFETY: `tex` holds an `Arc<TripleBufferSlot>` kept alive in `res.last_desktop_tex` on success.
        match unsafe {
            res.overlays
                .submit_d3d11_texture(OverlayId::Desktop, tex.raw_ptr())
        } {
            Ok(()) => {
                res.last_desktop_tex = Some(tex);
                if resized {
                    recovery::sync_monitors_on_resize(monitors, state);
                }
            }
            Err(err) => {
                eprintln!("[overlay] submit_d3d11_texture(Desktop) failed: {err}");
                let _ = res.overlays.clear_texture(OverlayId::Desktop);
                res.last_desktop_tex = None;
            }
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
) {
    if res.capturer.is_monitor_closed() || last_monitor_check.elapsed() >= MONITOR_POLL_INTERVAL {
        *last_monitor_check = Instant::now();
        recovery::refresh_monitors(monitors, state, res);
    }

    if res.capturer.is_device_lost() {
        recovery::recover_device(monitors, state, res);
        ui_rebuild_backoff.reset();
    } else if res.executor.needs_ui_texture_rebuild() && ui_rebuild_backoff.should_attempt(now_ms) {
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
}
