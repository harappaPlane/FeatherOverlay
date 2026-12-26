use std::time::{SystemTime, UNIX_EPOCH};

use windows::Media::Control::GlobalSystemMediaTransportControlsSession;

/// Maximum elapsed time trusted between `LastUpdatedTime` and "now" when
/// interpolating a playing session's position (guards corrupt/future stamps).
const MAX_TIMELINE_ADVANCE_100NS: i64 = 60 * 60 * 10_000_000;
/// 100ns ticks between the Windows epoch (1601) and the Unix epoch (1970).
const WINDOWS_EPOCH_OFFSET_100NS: i64 = 116_444_736_000_000_000;

/// Raw timeline reading in 100ns ticks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TimelineReading {
    pub(crate) start_100ns: i64,
    pub(crate) end_100ns: i64,
    pub(crate) raw_position_100ns: i64,
    pub(crate) last_updated_unix_100ns: i64,
}

/// Complete session reading exchanged between the GSMTC monitor and worker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SessionUpdate {
    pub(crate) has_session: bool,
    pub(crate) is_playing: bool,
    pub(crate) can_seek: bool,
    pub(crate) start_100ns: i64,
    pub(crate) end_100ns: i64,
    pub(crate) raw_position_100ns: i64,
    pub(crate) last_updated_unix_100ns: i64,
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) artwork_rgba_pm: Option<Vec<u8>>,
}

impl SessionUpdate {
    /// Computes the session position at "now", advancing only when playing.
    pub(crate) fn effective_position_100ns(&self) -> i64 {
        let mut position = self.raw_position_100ns;
        if self.has_session && self.is_playing && self.last_updated_unix_100ns > 0 {
            let now = unix_now_100ns();
            let advance = now.saturating_sub(self.last_updated_unix_100ns);
            if advance > 0 && advance <= MAX_TIMELINE_ADVANCE_100NS {
                position = position.saturating_add(advance);
            }
        }
        position
    }
}

/// Reads the session's raw timeline properties with default fallbacks.
pub(crate) fn read_timeline(
    session: &GlobalSystemMediaTransportControlsSession,
) -> TimelineReading {
    let Ok(timeline) = session.GetTimelineProperties() else {
        return TimelineReading::default();
    };
    let start_100ns = timeline.StartTime().map(|v| v.Duration).unwrap_or(0);
    let end_100ns = timeline.EndTime().map(|v| v.Duration).unwrap_or(0);
    let raw_position_100ns = timeline.Position().map(|v| v.Duration).unwrap_or(0);
    let last_updated_unix_100ns = timeline
        .LastUpdatedTime()
        .map(|v| v.UniversalTime.saturating_sub(WINDOWS_EPOCH_OFFSET_100NS))
        .unwrap_or(0);
    TimelineReading {
        start_100ns,
        end_100ns,
        raw_position_100ns,
        last_updated_unix_100ns,
    }
}

/// Returns the current Unix time in 100ns ticks, clamped on clock anomalies.
pub(crate) fn unix_now_100ns() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => (duration.as_nanos() / 100).min(i64::MAX as u128) as i64,
        Err(_) => 0,
    }
}
