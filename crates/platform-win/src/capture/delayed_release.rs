use std::collections::VecDeque;

/// Default number of frames an old buffer `Arc` is retained before dropping
/// to prevent GPU / OpenVR Use-After-Free during resize or monitor switches.
pub const DEFAULT_DELAY_FRAMES: u64 = 3;

/// Deferred drop queue that retains retired GPU resources (e.g. `Arc<TripleBufferSlot>`)
/// for at least `delay_frames` ticks before dropping them to prevent GPU Use-After-Free.
#[derive(Debug)]
pub struct DelayedReleaseQueue<T> {
    delay_frames: u64,
    entries: VecDeque<(u64, T)>,
}

impl<T> Default for DelayedReleaseQueue<T> {
    fn default() -> Self {
        Self::new(DEFAULT_DELAY_FRAMES)
    }
}

impl<T> DelayedReleaseQueue<T> {
    /// Creates a deferred release queue with the given frame retention threshold.
    #[must_use]
    pub fn new(delay_frames: u64) -> Self {
        Self {
            delay_frames,
            entries: VecDeque::with_capacity(8),
        }
    }

    /// Returns the configured frame delay threshold.
    #[must_use]
    pub const fn delay_frames(&self) -> u64 {
        self.delay_frames
    }

    /// Enqueues `item` to be dropped once `current_frame - queued_frame >= delay_frames`.
    pub fn push(&mut self, current_frame: u64, item: T) {
        self.entries.push_back((current_frame, item));
    }

    /// Drops all items whose age has reached `delay_frames`, returning the count dropped.
    pub fn recycle(&mut self, current_frame: u64) -> usize {
        let mut dropped = 0;
        while let Some((queued_frame, _)) = self.entries.front() {
            if current_frame.saturating_sub(*queued_frame) >= self.delay_frames {
                let _ = self.entries.pop_front();
                dropped += 1;
            } else {
                break;
            }
        }
        dropped
    }

    /// Immediately drops all queued items (e.g. after `ClearOverlayTexture` or device reset).
    pub fn drain_all(&mut self) -> usize {
        let count = self.entries.len();
        self.entries.clear();
        count
    }

    /// Returns the number of items currently waiting for deferred release.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no items are queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the pre-allocated capacity of the internal queue.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.entries.capacity()
    }
}
