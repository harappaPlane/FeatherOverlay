use std::thread;
use std::time::Duration;

use domain::{AppState, OverlayId};
use platform_win::{MonitorSnapshot, enumerate_monitors};

use super::session::RuntimeResources;

const DEVICE_LOST_BACKOFF: Duration = Duration::from_millis(500);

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
    let has_active_capture = res.capturer.current_hmonitor().is_some();
    if !should_refresh_monitors(closed, layout_changed, has_monitors, has_active_capture) {
        return;
    }

    let prev_hmon = monitors.hmonitor_at(state.current_monitor_idx).ok();
    *monitors = latest;
    let next_hmon = sync_monitor_topology(prev_hmon, monitors, state);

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
