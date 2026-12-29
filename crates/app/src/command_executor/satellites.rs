use domain::{MediaTickState, ToastKind, WRIST_TOAST_VISIBLE_SLOTS};
use platform_win::MediaDisplaySnapshot;
use ui_renderer::{
    ToastCardContent, WristBatteryRenderSnapshot, WristMediaRenderSnapshot,
    WristToastRenderSnapshot,
};

use super::CommandExecutor;
use super::dispatch::DispatchCtx;

/// Picks the media tick state consistent with the full display snapshot strings/artwork.
///
/// When generations match, the tick state is preferred (it carries interpolated position).
/// When they differ, the snapshot is newer (published before its tick metadata), so its
/// self-consistent fields are used with its title/artist/artwork.
fn coherent_media_state(state: MediaTickState, snap: &MediaDisplaySnapshot) -> MediaTickState {
    if snap.generation == state.generation {
        return state;
    }
    MediaTickState {
        generation: snap.generation,
        has_session: snap.has_session,
        is_playing: snap.is_playing,
        can_seek: snap.can_seek,
        position_secs: snap.position_secs,
        duration_secs: snap.duration_secs,
    }
}

impl CommandExecutor {
    pub(super) fn redraw_wrist_media(&mut self, ctx: &DispatchCtx<'_>) {
        let media_snap = ctx.media_service.snapshot();
        let state = ctx.state;
        let media = coherent_media_state(state.wrist.last_media, &media_snap);
        let snap = WristMediaRenderSnapshot {
            has_session: media.has_session,
            is_playing: media.is_playing,
            can_seek: media.can_seek,
            position_secs: media.position_secs,
            duration_secs: media.duration_secs,
            generation: media.generation,
            title: media_snap.title.as_str(),
            artist: media_snap.artist.as_str(),
            artwork_rgba_pm: media_snap.artwork_rgba_pm.as_deref(),
            hovered: state.wrist.media_hovered,
            pressed: state.wrist.media_pressed,
            language: state.effective_config().ui.language,
        };
        self.ui_bridge
            .render_and_upload_wrist_media(ctx.capture_hub.d3d(), ctx.overlays, &snap);
    }

    pub(super) fn redraw_wrist_battery(&mut self, ctx: &DispatchCtx<'_>) {
        let snap = WristBatteryRenderSnapshot::from_state(ctx.state);
        self.ui_bridge
            .render_and_upload_wrist_battery(ctx.capture_hub.d3d(), ctx.overlays, &snap);
    }

    pub(super) fn redraw_wrist_toast(&mut self, ctx: &DispatchCtx<'_>) {
        let payloads = ctx.notification_service.payload_snapshot();
        let entries = ctx.state.wrist.toast_list.visible_entries();
        let mut cards: [Option<ToastCardContent<'_>>; WRIST_TOAST_VISIBLE_SLOTS] =
            [None; WRIST_TOAST_VISIBLE_SLOTS];
        for (slot, entry) in entries.iter().enumerate() {
            let Some(entry) = entry else { continue };
            if let ToastKind::Windows { os_id } = entry.toast.kind
                && let Some(p) = payloads.get(&os_id)
            {
                cards[slot] = Some(ToastCardContent {
                    title: p.title.as_str(),
                    subtitle: p.app_name.as_str(),
                    body: p.body.as_str(),
                    icon_rgba_pm: p.icon_rgba_pm.as_deref(),
                });
            }
        }
        let snap = WristToastRenderSnapshot::from_state_with_cards(ctx.state, ctx.now_ms, cards);
        self.ui_bridge
            .render_and_upload_wrist_toast(ctx.capture_hub.d3d(), ctx.overlays, &snap);
    }
}
