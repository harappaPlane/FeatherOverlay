use domain::{AppState, MAX_DESKTOP_WINDOWS, OverlayId, WindowId};
use platform_win::{MonitorSnapshot, enumerate_monitors};

pub use super::backoff::{UI_REBUILD_BACKOFF_MS, UiRebuildBackoff};
pub(super) use super::device_recovery::recover_device;
use super::device_recovery::{has_missing_monitor, snapshot_window_hmons};
use super::session::RuntimeResources;

/// Remaps every active window's previously tracked `HMONITOR` against `latest` and updates
/// `state.remap_window_monitors`.
///
/// Missing or disconnected monitors fall back to the primary monitor index (`0` when empty).
/// Marks the wrist UI dirty so monitor counts stay up to date.
pub fn sync_monitor_topology(
    prev_hmons: [Option<isize>; MAX_DESKTOP_WINDOWS],
    latest: &MonitorSnapshot,
    state: &mut AppState,
) -> [Option<usize>; MAX_DESKTOP_WINDOWS] {
    let mut remapped = [None; MAX_DESKTOP_WINDOWS];
    let has_monitors = !latest.layout.monitors.is_empty();
    let primary = latest.layout.primary_index();
    for (wid, slot) in remapped.iter_mut().enumerate() {
        if state.window(wid as WindowId).is_none() {
            continue;
        }
        *slot = if has_monitors {
            Some(
                prev_hmons[wid]
                    .and_then(|h| latest.find_by_hmonitor(h))
                    .unwrap_or(primary),
            )
        } else {
            Some(0)
        };
    }
    state.remap_window_monitors(latest.layout.clone(), remapped);
    remapped
}

/// Returns `true` when `refresh_monitors` should re-sync topology and (re)attach capture:
/// on WGC `Closed`, on monitor layout hash change, or when at least one active window
/// references a monitor that does not currently have a live capture session.
///
/// Always returns `false` during idle 0-window waiting unless a layout change occurred.
#[must_use]
pub const fn should_refresh_monitors(
    closed: bool,
    layout_changed: bool,
    has_missing_referenced_monitor: bool,
) -> bool {
    closed || layout_changed || has_missing_referenced_monitor
}

/// Returns `true` when WGC capture must be detached and restarted after a topology refresh.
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

/// Marks every active window's desktop control bar dirty for redraw.
pub(super) fn mark_all_bars_dirty(state: &mut AppState) {
    for win in state.windows.iter_mut().flatten() {
        win.bar.dirty = true;
    }
}

/// Polls for monitor topology changes or WGC `Closed` events and remaps/reattaches affected windows.
pub(super) fn refresh_monitors(
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
    res: &mut RuntimeResources,
) {
    let closed = res.capture_hub.has_closed_monitor();
    let latest = match enumerate_monitors() {
        Ok(latest) => latest,
        Err(err) => {
            log::warn!("[capture] enumerate_monitors failed during recovery: {err}");
            return;
        }
    };
    let layout_changed = latest.layout_hash != monitors.layout_hash;
    let has_missing_referenced_monitor = has_missing_monitor(state, &latest, res);
    if !should_refresh_monitors(closed, layout_changed, has_missing_referenced_monitor) {
        return;
    }

    let closed_hmons = res.capture_hub.closed_hmonitors();
    let prev_hmons = snapshot_window_hmons(state, monitors, res);
    *monitors = latest;
    sync_monitor_topology(prev_hmons, monitors, state);

    for wid in 0..MAX_DESKTOP_WINDOWS {
        let id = wid as WindowId;
        let Some(win) = state.window(id) else {
            continue;
        };
        let next_hmon = monitors.hmonitor_at(win.monitor_idx).ok();
        let cur_hmon = res.capture_hub.window_hmonitor(id);
        let was_closed = cur_hmon.is_some_and(|h| closed_hmons.contains(&Some(h)));
        let target_alive = next_hmon.is_some_and(|h| res.capture_hub.has_active_session_for(h));

        if was_closed || cur_hmon != next_hmon {
            if let Err(err) = res.overlays.clear_texture(OverlayId::Desktop(id)) {
                log::warn!("[overlay] clear_texture(Desktop({id})) failed: {err}");
            }
            res.last_desktop_texs[wid] = None;
        }
        match next_hmon {
            Some(hmon) if cur_hmon != Some(hmon) || !target_alive => {
                if let Err(err) = res.overlays.clear_texture(OverlayId::Desktop(id)) {
                    log::warn!("[overlay] clear_texture(Desktop({id})) failed: {err}");
                }
                res.last_desktop_texs[wid] = None;
                if let Err(err) = res.capture_hub.attach_window(id, hmon, win.fps) {
                    log::error!("[capture] monitor recovery failed for window {id}: {err}");
                }
            }
            None => {
                res.capture_hub.detach_window(id);
            }
            Some(_) => {}
        }
    }
}

/// Returns `true` when `tex_size` differs from the previously displayed frame size
/// (falling back to the window's recorded monitor dimensions when no frame was stored).
pub(super) fn frame_size_changed(
    last_size: Option<(u32, u32)>,
    monitors: &MonitorSnapshot,
    monitor_idx: Option<usize>,
    tex_size: (u32, u32),
) -> bool {
    let expected = last_size.or_else(|| {
        monitor_idx.and_then(|idx| {
            monitors
                .layout
                .monitors
                .get(idx)
                .map(|m| (m.width as u32, m.height as u32))
        })
    });
    expected.is_some_and(|prev| prev != tex_size)
}

/// Re-enumerates monitors after a capture-size change and syncs topology without
/// restarting live WGC sessions when all referenced monitors are still present.
pub(super) fn sync_monitors_on_resize(
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
    res: &RuntimeResources,
) {
    let latest = match enumerate_monitors() {
        Ok(latest) => latest,
        Err(err) => {
            log::warn!("[capture] enumerate_monitors failed during resize sync: {err}");
            return;
        }
    };
    let prev_hmons = snapshot_window_hmons(state, monitors, res);
    if prev_hmons
        .iter()
        .flatten()
        .any(|&h| latest.find_by_hmonitor(h).is_none())
    {
        return;
    }
    *monitors = latest;
    sync_monitor_topology(prev_hmons, monitors, state);
}
