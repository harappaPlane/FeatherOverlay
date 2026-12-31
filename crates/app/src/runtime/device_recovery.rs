use std::thread;
use std::time::Duration;

use domain::{AppState, MAX_DESKTOP_WINDOWS, WindowId};
use platform_win::MonitorSnapshot;

use super::recovery::mark_all_bars_dirty;
use super::session::RuntimeResources;

const DEVICE_LOST_BACKOFF: Duration = Duration::from_millis(500);

pub(super) fn has_missing_monitor(
    state: &AppState,
    latest: &MonitorSnapshot,
    res: &RuntimeResources,
) -> bool {
    if latest.layout.monitors.is_empty() {
        return false;
    }
    let primary = latest.layout.primary_index();
    for wid in 0..MAX_DESKTOP_WINDOWS {
        let id = wid as WindowId;
        if state.window(id).is_none() {
            continue;
        }
        let target_hmon = res
            .capture_hub
            .window_hmonitor(id)
            .filter(|&h| latest.find_by_hmonitor(h).is_some())
            .or_else(|| latest.hmonitor_at(primary).ok());
        if let Some(hmon) = target_hmon
            && (res.capture_hub.window_hmonitor(id) != Some(hmon)
                || !res.capture_hub.has_active_session_for(hmon))
        {
            return true;
        }
    }
    false
}

pub(super) fn snapshot_window_hmons(
    state: &AppState,
    monitors: &MonitorSnapshot,
    res: &RuntimeResources,
) -> [Option<isize>; MAX_DESKTOP_WINDOWS] {
    let mut prev = [None; MAX_DESKTOP_WINDOWS];
    for (wid, slot) in prev.iter_mut().enumerate() {
        let id = wid as WindowId;
        if let Some(win) = state.window(id) {
            *slot = res
                .capture_hub
                .window_hmonitor(id)
                .or_else(|| monitors.hmonitor_at(win.monitor_idx).ok());
        }
    }
    prev
}

/// Handles a D3D11 device-lost condition by releasing inputs and detaching/dropping all
/// old-device textures before backoff, recreating `D3dContext`, reattaching active windows,
/// rebuilding core UI textures, and re-applying the theme laser color.
pub(super) fn recover_device(
    monitors: &MonitorSnapshot,
    state: &mut AppState,
    res: &mut RuntimeResources,
) {
    log::warn!("[d3d] device lost detected; recovering after 500ms backoff");
    res.executor.release_all_inputs();
    if let Err(err) = res.overlays.clear_all_textures() {
        log::warn!("[overlay] clear_all_textures during device recovery failed: {err}");
    }
    res.last_desktop_texs = [const { None }; MAX_DESKTOP_WINDOWS];
    res.executor.release_ui_textures();
    thread::sleep(DEVICE_LOST_BACKOFF);

    res.capture_hub
        .set_preferred_adapter(res.vr_ctx.dxgi_adapter_index());
    if let Err(err) = res.capture_hub.recreate_d3d_device() {
        log::error!("[d3d] recreate_d3d_device failed: {err}");
        return;
    }
    for wid in 0..MAX_DESKTOP_WINDOWS {
        let id = wid as WindowId;
        if let Some(win) = state.window(id)
            && let Ok(target) = monitors.hmonitor_at(win.monitor_idx)
            && let Err(err) = res.capture_hub.attach_window(id, target, win.fps)
        {
            log::error!("[d3d] attach_window({id}) after recovery failed: {err}");
        }
    }
    res.executor.sync_keyboard_modifiers_for_state(state);
    if let Err(err) = res
        .executor
        .rebuild_ui_textures(res.capture_hub.d3d(), &res.overlays)
    {
        log::error!("[d3d] rebuild_ui_textures failed: {err}");
    }
    let laser = res.executor.active_palette().laser;
    res.executor.set_laser_color(&res.overlays, laser);
    state.wrist.dirty = true;
    state.wrist.media_dirty = true;
    state.wrist.battery_dirty = true;
    state.wrist.toast_dirty = true;
    state.settings.dirty = true;
    mark_all_bars_dirty(state);
}
