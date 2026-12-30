use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use domain::MediaControlCmd;
use windows::Foundation::{EventRegistrationToken, IAsyncOperation, TypedEventHandler};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

use super::compute_seek_target_100ns;
use super::session_track::TrackedSession;
use super::session_update::{SessionUpdate, read_timeline};
use super::thumbnail;

#[derive(Debug, Clone, Default)]
struct MediaCache {
    title: String,
    artist: String,
    artwork_rgba_pm: Option<Vec<u8>>,
    loaded: bool,
}

/// GSMTC session manager owner that tracks the current session and its events.
pub(crate) struct SessionMonitor {
    manager: GlobalSystemMediaTransportControlsSessionManager,
    manager_token: EventRegistrationToken,
    dirty: Arc<AtomicBool>,
    metadata_dirty: Arc<AtomicBool>,
    tracked: Option<TrackedSession>,
    media: MediaCache,
}

impl SessionMonitor {
    pub(crate) fn new(
        dirty: Arc<AtomicBool>,
        metadata_dirty: Arc<AtomicBool>,
    ) -> windows::core::Result<Self> {
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let dirty_flag = Arc::clone(&dirty);
        let metadata_flag = Arc::clone(&metadata_dirty);
        let handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            dirty_flag.store(true, Ordering::Release);
            metadata_flag.store(true, Ordering::Release);
            Ok(())
        });
        let manager_token = manager.CurrentSessionChanged(&handler)?;
        Ok(Self {
            manager,
            manager_token,
            dirty,
            metadata_dirty,
            tracked: None,
            media: MediaCache::default(),
        })
    }

    /// Refreshes session state; metadata/thumbnail reload only when requested.
    pub(crate) fn refresh(&mut self, force_metadata: bool) -> SessionUpdate {
        self.sync_session();
        let Some(tracked) = self.tracked.as_ref() else {
            self.media = MediaCache::default();
            return SessionUpdate::default();
        };
        if (force_metadata || !self.media.loaded)
            && let Some(media) = load_media(&tracked.session)
        {
            self.media = media;
        }
        let session = &tracked.session;
        let is_playing = session
            .GetPlaybackInfo()
            .ok()
            .and_then(|info| info.PlaybackStatus().ok())
            .is_some_and(|status| {
                status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
            });
        let timeline = read_timeline(session);
        let can_seek = timeline.end_100ns > timeline.start_100ns && timeline.end_100ns > 0;
        SessionUpdate {
            has_session: true,
            is_playing,
            can_seek,
            start_100ns: timeline.start_100ns,
            end_100ns: timeline.end_100ns,
            raw_position_100ns: timeline.raw_position_100ns,
            last_updated_unix_100ns: timeline.last_updated_unix_100ns,
            title: self.media.title.clone(),
            artist: self.media.artist.clone(),
            artwork_rgba_pm: self.media.artwork_rgba_pm.clone(),
        }
    }

    /// Executes a transport command against the currently tracked session.
    /// Returns `Some(target_100ns)` when a seek request was accepted so the worker
    /// can publish an optimistic position immediately.
    pub(crate) fn handle_command(&mut self, cmd: MediaControlCmd) -> Option<i64> {
        let tracked = self.tracked.as_ref()?;
        let session = &tracked.session;
        match cmd {
            MediaControlCmd::PlayPause => {
                if run_bool(session.TryTogglePlayPauseAsync()) {
                    self.dirty.store(true, Ordering::Release);
                }
                None
            }
            MediaControlCmd::Next => {
                if run_bool(session.TrySkipNextAsync()) {
                    self.dirty.store(true, Ordering::Release);
                }
                None
            }
            MediaControlCmd::Prev => {
                if run_bool(session.TrySkipPreviousAsync()) {
                    self.dirty.store(true, Ordering::Release);
                }
                None
            }
            MediaControlCmd::SeekRatio(ratio) => {
                let timeline = read_timeline(session);
                let target =
                    compute_seek_target_100ns(timeline.start_100ns, timeline.end_100ns, ratio)?;
                run_bool(session.TryChangePlaybackPositionAsync(target)).then_some(target)
            }
        }
    }

    fn sync_session(&mut self) {
        let current = self.manager.GetCurrentSession().ok();
        let same = match (&self.tracked, &current) {
            (None, None) => true,
            (Some(tracked), Some(session)) => tracked.session == *session,
            _ => false,
        };
        if same {
            return;
        }
        self.tracked = None;
        self.media = MediaCache::default();
        if let Some(session) = current {
            self.tracked = TrackedSession::attach(session, &self.dirty, &self.metadata_dirty);
        }
    }
}

fn load_media(session: &GlobalSystemMediaTransportControlsSession) -> Option<MediaCache> {
    let props = match session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
        Ok(props) => props,
        Err(err) => {
            log::debug!("[media] TryGetMediaPropertiesAsync failed: {err}");
            return None;
        }
    };
    let title = props
        .Title()
        .map(|value| value.to_string_lossy())
        .unwrap_or_default();
    let artist = props
        .Artist()
        .map(|value| value.to_string_lossy())
        .unwrap_or_default();
    let artwork_rgba_pm = props
        .Thumbnail()
        .ok()
        .and_then(|thumbnail_ref| thumbnail::decode_thumbnail_rgba_pm(&thumbnail_ref));
    Some(MediaCache {
        title,
        artist,
        artwork_rgba_pm,
        loaded: true,
    })
}

impl Drop for SessionMonitor {
    fn drop(&mut self) {
        self.tracked = None;
        super::session_track::release_event_handler(
            self.manager.RemoveCurrentSessionChanged(self.manager_token),
        );
    }
}

fn run_bool(operation: windows::core::Result<IAsyncOperation<bool>>) -> bool {
    match operation.and_then(|op| op.get()) {
        Ok(ok) => ok,
        Err(err) => {
            log::warn!("[media] GSMTC control command failed: {err}");
            false
        }
    }
}
