use std::time::{Duration, Instant};

use domain::AppState;
use platform_win::MonitorSnapshot;

use super::recovery::{self, UiRebuildBackoff};
use super::session::RuntimeResources;

const MONITOR_POLL_INTERVAL: Duration = Duration::from_secs(2);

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
