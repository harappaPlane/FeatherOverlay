use std::time::Instant;

use domain::{AppState, PerformanceConfig, ThemePalette};
use platform_win::HighResTimer;

use crate::latency::LATENCY_RING_CAPACITY;
use crate::perf_breakdown::{PerfBreakdown, TickPhaseNanos};

use super::args::{is_active_loop_mode, target_frame_interval};
use super::session::RuntimeResources;

pub(super) fn sync_theme_if_changed(
    res: &mut RuntimeResources,
    state: &mut AppState,
    palette: ThemePalette,
    generation: u64,
) {
    let diff = res.executor.sync_theme_diff(palette, generation);
    if diff.laser_changed {
        res.executor
            .set_laser_color(res.capture_hub.d3d(), &res.overlays, palette.laser);
    }
    if diff.ui_changed {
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
