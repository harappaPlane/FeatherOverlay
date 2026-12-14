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
    if !closed && latest.layout_hash == monitors.layout_hash {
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

/// Handles a D3D11 device-lost condition by detaching all OpenVR textures first,
/// recreating the D3D11 device/WGC session after a backoff, and rebuilding UI textures.
pub(super) fn recover_device(
    monitors: &MonitorSnapshot,
    state: &AppState,
    res: &mut RuntimeResources,
) {
    eprintln!("[d3d] device lost detected; recovering after 500ms backoff");
    // Always detach ALL bound overlay textures BEFORE dropping `last_desktop_tex` or GPU objects.
    let _ = res.overlays.clear_all_textures();
    res.last_desktop_tex = None;
    thread::sleep(DEVICE_LOST_BACKOFF);

    let target = monitors.hmonitor_at(state.current_monitor_idx).ok();
    if let Err(err) = res.capturer.recover_device(target) {
        eprintln!("[d3d] recover_device failed: {err}");
        return;
    }
    if let Err(err) = res
        .executor
        .rebuild_ui_textures(res.capturer.d3d(), &res.overlays)
    {
        eprintln!("[d3d] rebuild_ui_textures failed: {err}");
    }
}
