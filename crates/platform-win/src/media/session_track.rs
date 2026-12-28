use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, TimelinePropertiesChangedEventArgs,
};

/// Active GSMTC session plus the event tokens registered on it.
pub(crate) struct TrackedSession {
    pub(crate) session: GlobalSystemMediaTransportControlsSession,
    media_token: EventRegistrationToken,
    playback_token: EventRegistrationToken,
    timeline_token: EventRegistrationToken,
}

impl TrackedSession {
    pub(crate) fn attach(
        session: GlobalSystemMediaTransportControlsSession,
        dirty: &Arc<AtomicBool>,
        metadata_dirty: &Arc<AtomicBool>,
    ) -> Option<Self> {
        let media_flag = Arc::clone(dirty);
        let meta_flag = Arc::clone(metadata_dirty);
        let media_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            MediaPropertiesChangedEventArgs,
        >::new(move |_, _| {
            media_flag.store(true, Ordering::Release);
            meta_flag.store(true, Ordering::Release);
            Ok(())
        });
        let playback_flag = Arc::clone(dirty);
        let playback_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            PlaybackInfoChangedEventArgs,
        >::new(move |_, _| {
            playback_flag.store(true, Ordering::Release);
            Ok(())
        });
        let timeline_flag = Arc::clone(dirty);
        let timeline_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            TimelinePropertiesChangedEventArgs,
        >::new(move |_, _| {
            timeline_flag.store(true, Ordering::Release);
            Ok(())
        });

        let media_token = match session.MediaPropertiesChanged(&media_handler) {
            Ok(token) => token,
            Err(err) => {
                log::warn!("[media] MediaPropertiesChanged subscription failed: {err}");
                return None;
            }
        };
        let playback_token = match session.PlaybackInfoChanged(&playback_handler) {
            Ok(token) => token,
            Err(err) => {
                log::warn!("[media] PlaybackInfoChanged subscription failed: {err}");
                release_event_handler(session.RemoveMediaPropertiesChanged(media_token));
                return None;
            }
        };
        let timeline_token = match session.TimelinePropertiesChanged(&timeline_handler) {
            Ok(token) => token,
            Err(err) => {
                log::warn!("[media] TimelinePropertiesChanged subscription failed: {err}");
                release_event_handler(session.RemovePlaybackInfoChanged(playback_token));
                release_event_handler(session.RemoveMediaPropertiesChanged(media_token));
                return None;
            }
        };
        Some(Self {
            session,
            media_token,
            playback_token,
            timeline_token,
        })
    }
}

impl Drop for TrackedSession {
    fn drop(&mut self) {
        release_event_handler(self.session.RemoveMediaPropertiesChanged(self.media_token));
        release_event_handler(self.session.RemovePlaybackInfoChanged(self.playback_token));
        release_event_handler(
            self.session
                .RemoveTimelinePropertiesChanged(self.timeline_token),
        );
    }
}

/// Ignores event-removal errors caused by an already torn-down WinRT source.
pub(super) fn release_event_handler(result: windows::core::Result<()>) {
    match result {
        Ok(()) => {}
        Err(err) => {
            // The session/manager is normally tearing down; handlers drop with it.
            log::debug!("[media] event handler removal failed during teardown: {err}");
        }
    }
}
