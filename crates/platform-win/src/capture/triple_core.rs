use std::cell::Cell;
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

/// Mask extracting the slot index (`0..3`) from the packed shared state.
pub const IDX_MASK: u8 = 0b11;
/// Bit set in the packed shared state when the shared slot holds an unread frame.
pub const DIRTY_BIT: u8 = 0b100;

/// Lock-free single-producer / single-consumer triple-buffer index core.
///
/// All handoff between producer and consumer happens through a single
/// `AtomicU8` (`shared`) holding `slot_index | DIRTY_BIT`, so no intermediate
/// state is ever observable by the other side. The invariant
/// `{write_idx, shared & IDX_MASK, displaying_idx} == {0, 1, 2}` always holds.
///
/// `write_idx` is owned exclusively by the producer and `displaying_idx`
/// exclusively by the consumer; they are atomics only so the core is `Sync`
/// (accessed with `Relaxed` ordering).
#[derive(Debug)]
pub struct TripleBufferCore {
    write_idx: AtomicU8,
    shared: AtomicU8,
    displaying_idx: AtomicU8,
}

impl Default for TripleBufferCore {
    fn default() -> Self {
        Self::new()
    }
}

impl TripleBufferCore {
    /// Creates the initial state: `displaying = 0`, `write = 1`, `shared = 2` (clean).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            write_idx: AtomicU8::new(1),
            shared: AtomicU8::new(2),
            displaying_idx: AtomicU8::new(0),
        }
    }

    /// Producer: returns the slot index exclusively owned for writing.
    #[must_use]
    pub fn write_index(&self) -> usize {
        usize::from(self.write_idx.load(Ordering::Relaxed))
    }

    /// Producer: publishes the slot just written as the latest frame (setting
    /// the dirty bit) and takes ownership of the previously shared slot as the
    /// next write slot.
    ///
    /// Returns the index of the slot that was **just published** (the value
    /// [`write_index`](Self::write_index) returned before this call). Call
    /// [`write_index`](Self::write_index) afterwards to get the next write slot.
    pub fn commit_write(&self) -> usize {
        let w = self.write_idx.load(Ordering::Relaxed);
        let prev = self.shared.swap(w | DIRTY_BIT, Ordering::AcqRel);
        self.write_idx.store(prev & IDX_MASK, Ordering::Relaxed);
        usize::from(w)
    }

    /// Consumer: if a new frame was published since the last acquire, returns
    /// the old displaying slot to the shared position (clean) and takes the
    /// latest published slot for display, returning its index.
    pub fn acquire_display(&self) -> Option<usize> {
        if (self.shared.load(Ordering::Acquire) & DIRTY_BIT) == 0 {
            return None;
        }
        let cur = self.displaying_idx.load(Ordering::Relaxed);
        let prev = self.shared.swap(cur, Ordering::AcqRel);
        let next = prev & IDX_MASK;
        self.displaying_idx.store(next, Ordering::Relaxed);
        Some(usize::from(next))
    }

    /// Returns the slot index currently held by the consumer for display.
    #[must_use]
    pub fn displaying_index(&self) -> usize {
        usize::from(self.displaying_idx.load(Ordering::Relaxed))
    }

    /// Returns the slot index currently parked in the shared position.
    #[must_use]
    pub fn shared_index(&self) -> usize {
        usize::from(self.shared.load(Ordering::Acquire) & IDX_MASK)
    }

    /// Returns `true` if a published frame has not yet been acquired.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        (self.shared.load(Ordering::Acquire) & DIRTY_BIT) != 0
    }

    /// Returns `(write_idx, shared_idx, displaying_idx, dirty)` for diagnostics/tests.
    #[must_use]
    pub fn snapshot(&self) -> (usize, usize, usize, bool) {
        let shared = self.shared.load(Ordering::Acquire);
        (
            self.write_index(),
            usize::from(shared & IDX_MASK),
            self.displaying_index(),
            (shared & DIRTY_BIT) != 0,
        )
    }

    /// Returns `true` if the three indices form a permutation of `{0, 1, 2}`.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        let (w, s, d, _) = self.snapshot();
        w < 3 && s < 3 && d < 3 && w != s && s != d && w != d
    }
}

/// Type-enforced single-producer handle for [`TripleBufferCore`].
///
/// `!Clone` and `!Sync` prevent split ownership or concurrent `&self` access.
pub struct TripleBufferProducer {
    core: Arc<TripleBufferCore>,
    _not_sync: PhantomData<Cell<()>>,
}

// SAFETY: the handle is `!Sync` and `!Clone`, so moving it to the WGC producer
// thread grants exclusive access to producer-side state.
unsafe impl Send for TripleBufferProducer {}

impl TripleBufferProducer {
    /// Producer: returns the slot index exclusively owned for writing.
    #[must_use]
    pub fn write_index(&self) -> usize {
        self.core.write_index()
    }

    /// Producer: publishes the slot just written and returns its index.
    pub fn commit_write(&mut self) -> usize {
        self.core.commit_write()
    }
}

/// Type-enforced single-consumer handle for [`TripleBufferCore`].
///
/// `!Clone` and `!Sync` prevent split ownership or concurrent `&self` access.
pub struct TripleBufferConsumer {
    core: Arc<TripleBufferCore>,
    _not_sync: PhantomData<Cell<()>>,
}

// SAFETY: the handle is `!Sync` and `!Clone`, so moving it to the consumer
// thread grants exclusive access to consumer-side state.
unsafe impl Send for TripleBufferConsumer {}

impl TripleBufferConsumer {
    /// Consumer: acquires the latest published slot, if any.
    pub fn acquire_display(&mut self) -> Option<usize> {
        self.core.acquire_display()
    }

    /// Returns the slot index currently held by the consumer for display.
    #[must_use]
    pub fn displaying_index(&self) -> usize {
        self.core.displaying_index()
    }
}

/// Creates a [`TripleBufferCore`] and returns its unique producer/consumer handles.
#[must_use]
pub fn split_triple_buffer_core() -> (TripleBufferProducer, TripleBufferConsumer) {
    let core = Arc::new(TripleBufferCore::new());
    let producer = TripleBufferProducer {
        core: Arc::clone(&core),
        _not_sync: PhantomData,
    };
    let consumer = TripleBufferConsumer {
        core,
        _not_sync: PhantomData,
    };
    (producer, consumer)
}
