use std::thread;
use std::time::Duration;

use domain::{AppState, OverlayId};
use platform_win::{MonitorSnapshot, enumerate_monitors};

use super::session::RuntimeResources;

const DEVICE_LOST_BACKOFF: Duration = Duration::from_millis(500);

/// Backoff applied between consecutive deferred UI texture rebuild failures.
pub const UI_REBUILD_BACKOFF_MS: u64 = 250;

/// Tracks consecutive `rebuild_ui_textures` failures and gates retry attempts.
#[derive(Debug, Default, Clone, Copy)]
pub struct UiRebuildBackoff {
    next_retry_ms: u64,
    failure_streak: u64,
}

impl UiRebuildBackoff {
    /// Creates a fresh state that permits the first attempt immediately.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_retry_ms: 0,
            failure_streak: 0,
        }
    }

    /// Returns `true` when `now_ms` has reached the next permitted retry time.
    #[must_use]
    pub const fn should_attempt(&self, now_ms: u64) -> bool {
        now_ms >= self.next_retry_ms
    }

    /// Records a failed attempt and returns `true` when the failure should be logged.
    pub fn record_failure(&mut self, now_ms: u64) -> bool {
        self.failure_streak = self.failure_streak.saturating_add(1);
        self.next_retry_ms = now_ms.saturating_add(UI_REBUILD_BACKOFF_MS);
        self.failure_streak == 1 || self.failure_streak.is_multiple_of(8)
    }

    /// Clears the failure streak and backoff after success or device recovery.
    pub fn reset(&mut self) {
        self.next_retry_ms = 0;
        self.failure_streak = 0;
    }

    /// Returns the current consecutive failure count.
    #[must_use]
    pub const fn failure_streak(&self) -> u64 {
        self.failure_streak
    }
}

/// Synchronizes `state` with a newly enumerated [`MonitorSnapshot`].
///
/// Tracks `prev_hmon` across monitor index shifts when still attached; otherwise
/// falls back to index `0` (primary). Marks the wrist UI dirty so `MON n` updates.
/// Returns the `HMONITOR` to capture, or `None` when zero monitors are available.
pub fn sync_monitor_topology(
    prev_hmon: Option<isize>,
    latest: &MonitorSnapshot,
    state: &mut AppState,
) -> Option<isize> {
    let next_idx = prev_hmon
        .and_then(|h| latest.find_by_hmonitor(h))
        .unwrap_or(0);
    state.set_monitor_layout_and_select(latest.layout.clone(), next_idx);
    state.wrist.dirty = true;
    latest.hmonitor_at(state.current_monitor_idx).ok()
}

/// Returns `true` when `refresh_monitors` should re-sync topology and (re)start capture:
/// on WGC `Closed`, on monitor layout hash change, or when monitors exist without an active
/// capture session (transient `switch_monitor` failure retry).
#[must_use]
pub const fn should_refresh_monitors(
    closed: bool,
    layout_changed: bool,
    has_monitors: bool,
    has_active_capture: bool,
) -> bool {
    closed || layout_changed || (has_monitors && !has_active_capture)
}

/// Returns `true` when WGC capture must be detached and restarted after a topology refresh.
///
/// When the previously captured monitor is still the target and its capture session is
/// still alive (same `HMONITOR`), the existing WGC session can keep running.
#[must_use]
pub const fn should_restart_wgc(
    closed: bool,
    prev_hmon: Option<isize>,
    next_hmon: Option<isize>,
    active_hmon: Option<isize>,
) -> bool {
    closed || !same_hmon(next_hmon, prev_hmon) || !same_hmon(active_hmon, next_hmon)
}

const fn same_hmon(a: Option<isize>, b: Option<isize>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        (None, None) => true,
        _ => false,
    }
}

/// Polls for monitor topology changes or WGC `Closed` events and switches/stops capture safely.
pub(super) fn refresh_monitors(
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
    res: &mut RuntimeResources,
) {
    let closed = res.capturer.is_monitor_closed();
    let Ok(latest) = enumerate_monitors() else {
        return;
    };
    let layout_changed = latest.layout_hash != monitors.layout_hash;
    let has_monitors = !latest.layout.monitors.is_empty();
    let active_hmon = res.capturer.current_hmonitor();
    let has_active_capture = active_hmon.is_some();
    if !should_refresh_monitors(closed, layout_changed, has_monitors, has_active_capture) {
        return;
    }

    let prev_hmon = monitors.hmonitor_at(state.current_monitor_idx).ok();
    *monitors = latest;
    let next_hmon = sync_monitor_topology(prev_hmon, monitors, state);
    if !should_restart_wgc(closed, prev_hmon, next_hmon, active_hmon) {
        return;
    }

    // Detach the OpenVR desktop texture and drop `last_desktop_tex` BEFORE changing WGC state.
    let _ = res.overlays.clear_texture(OverlayId::Desktop);
    res.last_desktop_tex = None;

    match next_hmon {
        Some(hmon) => {
            if let Err(err) = res.capturer.switch_monitor(hmon) {
                eprintln!("[capture] monitor recovery failed: {err}");
            }
        }
        None => {
            res.capturer.stop();
        }
    }
}

/// Returns `true` when `tex_size` differs from the previously displayed frame size
/// (falling back to the current monitor's recorded dimensions when no frame was stored).
pub(super) fn frame_size_changed(
    last_size: Option<(u32, u32)>,
    monitors: &MonitorSnapshot,
    state: &AppState,
    tex_size: (u32, u32),
) -> bool {
    let expected = last_size.or_else(|| {
        monitors
            .layout
            .monitors
            .get(state.current_monitor_idx)
            .map(|m| (m.width as u32, m.height as u32))
    });
    expected.is_some_and(|prev| prev != tex_size)
}

/// Re-enumerates monitors after a capture-size change and syncs topology without
/// restarting the live WGC session when the captured monitor is still present.
pub(super) fn sync_monitors_on_resize(monitors: &mut MonitorSnapshot, state: &mut AppState) {
    let Ok(latest) = enumerate_monitors() else {
        return;
    };
    let prev_hmon = monitors.hmonitor_at(state.current_monitor_idx).ok();
    if prev_hmon.and_then(|h| latest.find_by_hmonitor(h)).is_none() {
        return;
    }
    *monitors = latest;
    let _ = sync_monitor_topology(prev_hmon, monitors, state);
}

/// Handles a D3D11 device-lost condition by releasing inputs and detaching/dropping all
/// old-device textures before backoff, recreating `D3dContext`, and independently restarting
/// monitor capture and rebuilding UI textures.
pub(super) fn recover_device(
    monitors: &MonitorSnapshot,
    state: &AppState,
    res: &mut RuntimeResources,
) {
    eprintln!("[d3d] device lost detected; recovering after 500ms backoff");
    // Release inputs and detach/drop ALL old-device textures BEFORE backoff & device recreation.
    res.executor.release_all_inputs();
    let _ = res.overlays.clear_all_textures();
    res.last_desktop_tex = None;
    res.executor.release_ui_textures();
    thread::sleep(DEVICE_LOST_BACKOFF);

    res.capturer
        .set_preferred_adapter(res.vr_ctx.dxgi_adapter_index());
    if let Err(err) = res.capturer.recreate_d3d_device() {
        eprintln!("[d3d] recreate_d3d_device failed: {err}");
        return;
    }
    if let Ok(target) = monitors.hmonitor_at(state.current_monitor_idx)
        && let Err(err) = res.capturer.start_monitor(target)
    {
        eprintln!("[d3d] start_monitor after recovery failed: {err}");
    }
    if let Err(err) = res
        .executor
        .rebuild_ui_textures(res.capturer.d3d(), &res.overlays)
    {
        eprintln!("[d3d] rebuild_ui_textures failed: {err}");
    }
}
