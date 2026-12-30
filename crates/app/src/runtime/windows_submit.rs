use domain::{AppState, MAX_DESKTOP_WINDOWS, OverlayId, WindowId};
use platform_win::{CapturedTexture, MonitorSnapshot};

use super::recovery;
use super::session::RuntimeResources;

/// Polls [`MonitorCaptureHub`](platform_win::MonitorCaptureHub) once per tick and submits
/// updated textures synchronously to every visible window referencing each updated `HMONITOR`.
///
/// Newly attached visible windows whose `last_desktop_texs[wid]` is still `None` also pull
/// `latest_texture_for_window(wid)` without advancing the triple-buffer consumer state.
pub(super) fn submit_desktop_textures(
    res: &mut RuntimeResources,
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
) -> u8 {
    if state.visible_window_count() == 0 {
        return 0;
    }

    let updates = res.capture_hub.poll_updates();
    let mut submitted_mask = 0u8;
    let mut submitted_count = 0u8;
    let mut any_resized = false;

    for upd in updates.into_iter().flatten() {
        if upd.resized {
            any_resized = true;
        }
        for wid in 0..MAX_DESKTOP_WINDOWS {
            let id = wid as WindowId;
            if !upd.includes_window(id) || state.window(id).is_none() {
                continue;
            }
            if detect_window_resize(
                res.last_desktop_texs[wid].as_ref(),
                monitors,
                state,
                id,
                upd.texture.size(),
            ) {
                any_resized = true;
            }
            if submit_for_window(res, id, upd.texture.clone()) {
                submitted_mask |= 1u8 << wid;
                submitted_count = submitted_count.saturating_add(1);
            }
        }
    }

    for wid in 0..MAX_DESKTOP_WINDOWS {
        let id = wid as WindowId;
        if (submitted_mask & (1u8 << wid)) != 0
            || res.last_desktop_texs[wid].is_some()
            || state.window(id).is_none()
        {
            continue;
        }
        if let Some(tex) = res.capture_hub.latest_texture_for_window(id) {
            if detect_window_resize(None, monitors, state, id, tex.size()) {
                any_resized = true;
            }
            if submit_for_window(res, id, tex) {
                submitted_count = submitted_count.saturating_add(1);
            }
        }
    }

    if any_resized {
        recovery::sync_monitors_on_resize(monitors, state, res);
    }
    submitted_count
}

fn detect_window_resize(
    last_tex: Option<&CapturedTexture>,
    monitors: &MonitorSnapshot,
    state: &AppState,
    window_id: WindowId,
    tex_size: (u32, u32),
) -> bool {
    let last_size = last_tex.map(CapturedTexture::size);
    let monitor_idx = state.window(window_id).map(|w| w.monitor_idx);
    recovery::frame_size_changed(last_size, monitors, monitor_idx, tex_size)
}

fn submit_for_window(
    res: &mut RuntimeResources,
    window_id: WindowId,
    tex: CapturedTexture,
) -> bool {
    let wid = usize::from(window_id);
    let overlay_id = OverlayId::Desktop(window_id);
    // SAFETY: `tex` holds an `Arc<TripleBufferSlot>` kept alive in `res.last_desktop_texs[wid]`
    // upon success, preventing premature slot release while OpenVR displays it.
    match unsafe { res.overlays.submit_d3d11_texture(overlay_id, tex.raw_ptr()) } {
        Ok(()) => {
            res.last_desktop_texs[wid] = Some(tex);
            true
        }
        Err(err) => {
            log::error!("[overlay] submit_d3d11_texture({overlay_id:?}) failed: {err}");
            if let Err(clear_err) = res.overlays.clear_texture(overlay_id) {
                log::warn!("[overlay] clear_texture({overlay_id:?}) failed: {clear_err}");
            }
            res.last_desktop_texs[wid] = None;
            false
        }
    }
}
