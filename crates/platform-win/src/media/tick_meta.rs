use std::sync::atomic::{AtomicI64, AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

use domain::MediaTickState;

use super::compute_timeline_state;

const FLAG_HAS_SESSION: u8 = 1 << 0;
const FLAG_IS_PLAYING: u8 = 1 << 1;
const FLAG_CAN_SEEK: u8 = 1 << 2;

/// Values published by the worker into [`MediaTickMeta`] atomics.
pub(crate) struct MediaTickValues {
    pub(crate) has_session: bool,
    pub(crate) is_playing: bool,
    pub(crate) can_seek: bool,
    pub(crate) start_100ns: i64,
    pub(crate) end_100ns: i64,
    pub(crate) pos_100ns: i64,
}

/// Lock-free media timeline metadata shared between the worker and tick callers.
pub(crate) struct MediaTickMeta {
    generation: AtomicU64,
    flags: AtomicU8,
    start_100ns: AtomicI64,
    end_100ns: AtomicI64,
    pos_100ns: AtomicI64,
    updated_ms: AtomicU64,
    base: Instant,
}

impl MediaTickMeta {
    pub(crate) fn new() -> Self {
        Self {
            generation: AtomicU64::new(0),
            flags: AtomicU8::new(0),
            start_100ns: AtomicI64::new(0),
            end_100ns: AtomicI64::new(0),
            pos_100ns: AtomicI64::new(0),
            updated_ms: AtomicU64::new(0),
            base: Instant::now(),
        }
    }

    pub(crate) fn publish(&self, generation: u64, values: MediaTickValues) {
        let flags = (if values.has_session {
            FLAG_HAS_SESSION
        } else {
            0
        }) | (if values.is_playing {
            FLAG_IS_PLAYING
        } else {
            0
        }) | (if values.can_seek { FLAG_CAN_SEEK } else { 0 });
        self.start_100ns
            .store(values.start_100ns, Ordering::Release);
        self.end_100ns.store(values.end_100ns, Ordering::Release);
        self.pos_100ns.store(values.pos_100ns, Ordering::Release);
        self.flags.store(flags, Ordering::Release);
        self.generation.store(generation, Ordering::Release);
        self.updated_ms.store(self.now_ms(), Ordering::Release);
    }

    pub(crate) fn poll(&self) -> MediaTickState {
        let generation = self.generation.load(Ordering::Acquire);
        let flags = self.flags.load(Ordering::Acquire);
        let has_session = flags & FLAG_HAS_SESSION != 0;
        let is_playing = flags & FLAG_IS_PLAYING != 0;
        let stored_can_seek = flags & FLAG_CAN_SEEK != 0;
        if !has_session {
            return MediaTickState {
                generation,
                ..MediaTickState::default()
            };
        }
        let start = self.start_100ns.load(Ordering::Acquire);
        let end = self.end_100ns.load(Ordering::Acquire);
        let pos = self.pos_100ns.load(Ordering::Acquire);
        let updated = self.updated_ms.load(Ordering::Acquire);
        let elapsed_secs = self.now_ms().saturating_sub(updated) as f64 / 1000.0;
        let (timeline_seek, position_secs, duration_secs) =
            compute_timeline_state(start, end, pos, is_playing, elapsed_secs);
        MediaTickState {
            generation,
            has_session,
            is_playing,
            can_seek: stored_can_seek && timeline_seek,
            position_secs,
            duration_secs,
        }
    }

    fn now_ms(&self) -> u64 {
        self.base.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
    }
}
