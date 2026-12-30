use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;
use domain::MediaControlCmd;

use super::session_update::{self, SessionUpdate};
use super::tick_meta::MediaTickValues;
use super::{MediaDisplaySnapshot, MediaTickMeta, compute_timeline_state, gsmtc};

const REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const METADATA_FORCE_INTERVAL: Duration = Duration::from_secs(5);
const COMMAND_POLL_INTERVAL: Duration = Duration::from_millis(100);
const SEEK_OPTIMISTIC_HOLD: Duration = Duration::from_millis(400);
const SEEK_STALE_TOLERANCE_100NS: i64 = 20_000_000;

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
    let mut monitor =
        match gsmtc::SessionMonitor::new(Arc::clone(&dirty), Arc::clone(&metadata_dirty)) {
            Ok(monitor) => monitor,
            Err(err) => {
                log::warn!("[media] GSMTC session monitor unavailable: {err}");
                idle_until_stopped(&cmd_rx, &stop);
                return;
            }
        };
    let mut last_update: Option<SessionUpdate> = None;
    let mut generation = 0u64;
    let mut last_refresh: Option<Instant> = None;
    let mut last_metadata: Option<Instant> = None;
    let mut optimistic_seek: Option<(i64, Instant)> = None;

    while !stop.load(std::sync::atomic::Ordering::Acquire) {
        let Some(latest_seek) = drain_commands(&cmd_rx, &mut monitor) else {
            break;
        };
        if let Some(target_100ns) = latest_seek {
            apply_optimistic_seek(
                target_100ns,
                &snapshot,
                &meta,
                &mut last_update,
                &mut generation,
                &mut optimistic_seek,
            );
        }
        let refresh_due = dirty.swap(false, std::sync::atomic::Ordering::AcqRel)
            || last_refresh.is_none_or(|at| at.elapsed() >= REFRESH_INTERVAL);
        let metadata_due = metadata_dirty.swap(false, std::sync::atomic::Ordering::AcqRel)
            || last_metadata.is_none_or(|at| at.elapsed() >= METADATA_FORCE_INTERVAL);
        if refresh_due || metadata_due {
            let mut update = monitor.refresh(metadata_due);
            guard_optimistic_seek(&mut update, last_update.as_ref(), &mut optimistic_seek);
            last_refresh = Some(Instant::now());
            if metadata_due {
                last_metadata = Some(Instant::now());
            }
            publish_if_changed(&snapshot, &meta, &mut last_update, &mut generation, &update);
        }
        match cmd_rx.recv_timeout(COMMAND_POLL_INTERVAL) {
            Ok(cmd) => {
                if let Some(target_100ns) = monitor.handle_command(cmd) {
                    apply_optimistic_seek(
                        target_100ns,
                        &snapshot,
                        &meta,
                        &mut last_update,
                        &mut generation,
                        &mut optimistic_seek,
                    );
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn drain_commands(
    cmd_rx: &Receiver<MediaControlCmd>,
    monitor: &mut gsmtc::SessionMonitor,
) -> Option<Option<i64>> {
    let mut last_seek = None;
    loop {
        match cmd_rx.try_recv() {
            Ok(cmd) => {
                if let Some(target) = monitor.handle_command(cmd) {
                    last_seek = Some(target);
                }
            }
            Err(TryRecvError::Empty) => return Some(last_seek),
            Err(TryRecvError::Disconnected) => return None,
        }
    }
}

fn apply_optimistic_seek(
    target_100ns: i64,
    snapshot: &ArcSwap<MediaDisplaySnapshot>,
    meta: &MediaTickMeta,
    last_update: &mut Option<SessionUpdate>,
    generation: &mut u64,
    optimistic_seek: &mut Option<(i64, Instant)>,
) {
    let Some(prev) = last_update.clone().filter(|u| u.has_session) else {
        return;
    };
    let next = SessionUpdate {
        raw_position_100ns: target_100ns,
        last_updated_unix_100ns: session_update::unix_now_100ns(),
        ..prev
    };
    publish_if_changed(snapshot, meta, last_update, generation, &next);
    *optimistic_seek = Some((target_100ns, Instant::now() + SEEK_OPTIMISTIC_HOLD));
}

fn guard_optimistic_seek(
    update: &mut SessionUpdate,
    last_update: Option<&SessionUpdate>,
    optimistic_seek: &mut Option<(i64, Instant)>,
) {
    let Some((target, until)) = *optimistic_seek else {
        return;
    };
    let same_track = last_update.is_some_and(|prev| {
        prev.has_session == update.has_session
            && prev.is_playing == update.is_playing
            && prev.title == update.title
    });
    if Instant::now() < until
        && same_track
        && (update.raw_position_100ns - target).abs() > SEEK_STALE_TOLERANCE_100NS
    {
        update.raw_position_100ns = target;
        update.last_updated_unix_100ns = session_update::unix_now_100ns();
    } else {
        *optimistic_seek = None;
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
