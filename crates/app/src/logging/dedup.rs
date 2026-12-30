use std::time::{Duration, Instant};

const SLOT_COUNT: usize = 16;

/// Decision returned by [`ErrorDeduper::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DedupDecision {
    /// Emit the log line, optionally reporting how many repeats were suppressed.
    Emit { suppressed_before: u64 },
    /// Suppress a duplicate log line within the dedup window.
    Suppress,
}

#[derive(Debug, Clone, Copy)]
struct DedupSlot {
    file_hash: u64,
    line: u32,
    used: bool,
    last_emitted: Option<Instant>,
    suppressed: u64,
}

const EMPTY_SLOT: DedupSlot = DedupSlot {
    file_hash: 0,
    line: 0,
    used: false,
    last_emitted: None,
    suppressed: 0,
};

/// Fixed-size, allocation-free deduplicator for repeated error/warn log sites.
#[derive(Debug, Clone)]
pub struct ErrorDeduper {
    slots: [DedupSlot; SLOT_COUNT],
}

impl Default for ErrorDeduper {
    fn default() -> Self {
        Self::new()
    }
}

impl ErrorDeduper {
    /// Creates an empty deduplicator with 16 reusable slots.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [EMPTY_SLOT; SLOT_COUNT],
        }
    }

    /// Checks `(file, line)` at `now`, suppressing repeats within `window`.
    pub fn check(
        &mut self,
        file: &'static str,
        line: u32,
        now: Instant,
        window: Duration,
    ) -> DedupDecision {
        self.check_with_hash(hash_file(file), line, now, window)
    }

    pub(crate) fn check_str(
        &mut self,
        file: &str,
        line: u32,
        now: Instant,
        window: Duration,
    ) -> DedupDecision {
        self.check_with_hash(hash_file(file), line, now, window)
    }

    fn check_with_hash(
        &mut self,
        file_hash: u64,
        line: u32,
        now: Instant,
        window: Duration,
    ) -> DedupDecision {
        if let Some(slot) = self
            .slots
            .iter_mut()
            .find(|slot| slot.used && slot.file_hash == file_hash && slot.line == line)
        {
            let elapsed = slot
                .last_emitted
                .map_or(window, |last| now.saturating_duration_since(last));
            if elapsed < window {
                slot.suppressed = slot.suppressed.saturating_add(1);
                return DedupDecision::Suppress;
            }
            let suppressed_before = slot.suppressed;
            slot.suppressed = 0;
            slot.last_emitted = Some(now);
            return DedupDecision::Emit { suppressed_before };
        }

        let new_slot = DedupSlot {
            file_hash,
            line,
            used: true,
            last_emitted: Some(now),
            suppressed: 0,
        };
        if let Some(free) = self.slots.iter_mut().find(|slot| !slot.used) {
            *free = new_slot;
            return DedupDecision::Emit {
                suppressed_before: 0,
            };
        }
        let oldest = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.used)
            .min_by_key(|(_, slot)| slot.last_emitted)
            .map_or(0, |(idx, _)| idx);
        self.slots[oldest] = new_slot;
        DedupDecision::Emit {
            suppressed_before: 0,
        }
    }
}

fn hash_file(file: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in file.as_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
#[path = "dedup_tests.rs"]
mod tests;
