use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;
use domain::MediaControlCmd;

use super::session_update::SessionUpdate;
use super::tick_meta::MediaTickValues;
use super::{MediaDisplaySnapshot, MediaTickMeta, compute_timeline_state, gsmtc};

const REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const METADATA_FORCE_INTERVAL: Duration = Duration::from_secs(5);
const COMMAND_POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(crate) fn run_worker(
    snapshot: Arc<ArcSwap<MediaDisplaySnapshot>>,
    meta: Arc<MediaTickMeta>,
    cmd_rx: Receiver<MediaControlCmd>,
    stop: Arc<AtomicBool>,
) {
    let _com = match crate::com::init_com_mta() {
        Ok(guard) => guard,
        Err(err) => {
            log::error!("[media] worker COM MTA initialization failed: {err}");
            return;
        }
    };
    let dirty = Arc::new(AtomicBool::new(true));
    let metadata_dirty = Arc::new(AtomicBool::new(true));
    let Some(mut monitor) =
        gsmtc::SessionMonitor::new(Arc::clone(&dirty), Arc::clone(&metadata_dirty))
    else {
        idle_until_stopped(&cmd_rx, &stop);
        return;
    };
    let mut last_update: Option<SessionUpdate> = None;
    let mut generation = 0u64;
    let mut last_refresh: Option<Instant> = None;
    let mut last_metadata: Option<Instant> = None;

    while !stop.load(std::sync::atomic::Ordering::Acquire) {
        if drain_commands(&cmd_rx, &mut monitor) {
            break;
        }
        let refresh_due = dirty.swap(false, std::sync::atomic::Ordering::AcqRel)
            || last_refresh.is_none_or(|at| at.elapsed() >= REFRESH_INTERVAL);
        let metadata_due = metadata_dirty.swap(false, std::sync::atomic::Ordering::AcqRel)
            || last_metadata.is_none_or(|at| at.elapsed() >= METADATA_FORCE_INTERVAL);
        if refresh_due || metadata_due {
            let update = monitor.refresh(metadata_due);
            last_refresh = Some(Instant::now());
            if metadata_due {
                last_metadata = Some(Instant::now());
            }
            publish_if_changed(&snapshot, &meta, &mut last_update, &mut generation, &update);
        }
        match cmd_rx.recv_timeout(COMMAND_POLL_INTERVAL) {
            Ok(cmd) => monitor.handle_command(cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn drain_commands(cmd_rx: &Receiver<MediaControlCmd>, monitor: &mut gsmtc::SessionMonitor) -> bool {
    loop {
        match cmd_rx.try_recv() {
            Ok(cmd) => monitor.handle_command(cmd),
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => return true,
        }
    }
}

fn publish_if_changed(
    snapshot: &ArcSwap<MediaDisplaySnapshot>,
    meta: &MediaTickMeta,
    last_update: &mut Option<SessionUpdate>,
    generation: &mut u64,
    update: &SessionUpdate,
) {
    if last_update.as_ref() == Some(update) {
        return;
    }
    if content_changed(last_update.as_ref(), update) {
        *generation = generation.wrapping_add(1);
    }
    let effective_pos = update.effective_position_100ns();
    let (can_seek, position_secs, duration_secs) = compute_timeline_state(
        update.start_100ns,
        update.end_100ns,
        effective_pos,
        update.is_playing,
        0.0,
    );
    let next = MediaDisplaySnapshot {
        generation: *generation,
        has_session: update.has_session,
        is_playing: update.is_playing,
        can_seek,
        position_secs,
        duration_secs,
        title: update.title.clone(),
        artist: update.artist.clone(),
        artwork_rgba_pm: update.artwork_rgba_pm.clone(),
    };
    snapshot.store(Arc::new(next));
    meta.publish(
        *generation,
        MediaTickValues {
            has_session: update.has_session,
            is_playing: update.is_playing,
            can_seek,
            start_100ns: update.start_100ns,
            end_100ns: update.end_100ns,
            pos_100ns: effective_pos,
        },
    );
    *last_update = Some(update.clone());
}

fn content_changed(previous: Option<&SessionUpdate>, next: &SessionUpdate) -> bool {
    let Some(previous) = previous else {
        return next.has_session
            || !next.title.is_empty()
            || !next.artist.is_empty()
            || next.artwork_rgba_pm.is_some();
    };
    previous.has_session != next.has_session
        || previous.is_playing != next.is_playing
        || previous.can_seek != next.can_seek
        || previous.title != next.title
        || previous.artist != next.artist
        || previous.artwork_rgba_pm != next.artwork_rgba_pm
}

fn idle_until_stopped(cmd_rx: &Receiver<MediaControlCmd>, stop: &AtomicBool) {
    while !stop.load(std::sync::atomic::Ordering::Acquire) {
        match cmd_rx.recv_timeout(COMMAND_POLL_INTERVAL) {
            Ok(_command) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}
