use domain::{
    AppConfig, AppState, CommandBuffer, FrameInput, MAX_WRIST_TOASTS, MediaTickState, WallClockKey,
    WristToast,
};

/// Fixed-capacity FIFO queue for pending wrist toasts (zero heap allocations).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PendingToastQueue {
    slots: [Option<WristToast>; MAX_WRIST_TOASTS],
    head: usize,
    len: usize,
}

impl PendingToastQueue {
    /// Creates an empty toast queue.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [None; MAX_WRIST_TOASTS],
            head: 0,
            len: 0,
        }
    }

    /// Returns the number of queued toasts.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when no toasts are queued.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Pushes a toast to the back of the queue, overwriting the oldest entry if full.
    pub fn push(&mut self, toast: WristToast) {
        let idx = if self.len == MAX_WRIST_TOASTS {
            let overwrite = self.head;
            self.head = (self.head + 1) % MAX_WRIST_TOASTS;
            overwrite
        } else {
            let tail = (self.head + self.len) % MAX_WRIST_TOASTS;
            self.len += 1;
            tail
        };
        self.slots[idx] = Some(toast);
    }

    /// Pops the oldest toast from the front of the queue.
    pub fn pop_front(&mut self) -> Option<WristToast> {
        if self.len == 0 {
            return None;
        }
        let toast = self.slots[self.head].take();
        self.head = (self.head + 1) % MAX_WRIST_TOASTS;
        self.len -= 1;
        toast
    }
}

impl Extend<WristToast> for PendingToastQueue {
    fn extend<T: IntoIterator<Item = WristToast>>(&mut self, iter: T) {
        for toast in iter {
            self.push(toast);
        }
    }
}

/// Fixed-capacity FIFO queue for pending OS notification toast removals.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PendingOsRemovalQueue {
    slots: [Option<u32>; MAX_WRIST_TOASTS],
    head: usize,
    len: usize,
}

impl PendingOsRemovalQueue {
    /// Creates an empty removal queue.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [None; MAX_WRIST_TOASTS],
            head: 0,
            len: 0,
        }
    }

    /// Returns the number of queued removals.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when no removals are queued.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Pushes an OS toast id to the back, overwriting the oldest entry if full.
    pub fn push(&mut self, os_id: u32) {
        let idx = if self.len == MAX_WRIST_TOASTS {
            let overwrite = self.head;
            self.head = (self.head + 1) % MAX_WRIST_TOASTS;
            overwrite
        } else {
            let tail = (self.head + self.len) % MAX_WRIST_TOASTS;
            self.len += 1;
            tail
        };
        self.slots[idx] = Some(os_id);
    }

    /// Pops the oldest OS toast id from the front of the queue.
    pub fn pop_front(&mut self) -> Option<u32> {
        if self.len == 0 {
            return None;
        }
        let os_id = self.slots[self.head].take();
        self.head = (self.head + 1) % MAX_WRIST_TOASTS;
        self.len -= 1;
        os_id
    }
}

/// Applies a polled `FrameInput` to `state`, injecting the polled media tick state and
/// popping at most one queued toast when polling succeeded.
pub fn tick_with_polled_input<E>(
    state: &mut AppState,
    cfg: &AppConfig,
    polled: Result<FrameInput, E>,
    media_state: MediaTickState,
    pending_toasts: &mut PendingToastQueue,
    clock_fn: impl Fn() -> WallClockKey,
    cmd_buffer: &mut CommandBuffer,
) -> Result<WallClockKey, E> {
    let mut pending_os_removals = PendingOsRemovalQueue::new();
    tick_with_polled_input_and_removals(
        state,
        cfg,
        polled,
        media_state,
        pending_toasts,
        &mut pending_os_removals,
        clock_fn,
        cmd_buffer,
    )
}

/// Applies a polled `FrameInput` to `state`, also injecting the next pending OS toast
/// removal id ahead of the domain tick.
#[allow(clippy::too_many_arguments)]
pub fn tick_with_polled_input_and_removals<E>(
    state: &mut AppState,
    cfg: &AppConfig,
    polled: Result<FrameInput, E>,
    media_state: MediaTickState,
    pending_toasts: &mut PendingToastQueue,
    pending_os_removals: &mut PendingOsRemovalQueue,
    clock_fn: impl Fn() -> WallClockKey,
    cmd_buffer: &mut CommandBuffer,
) -> Result<WallClockKey, E> {
    let mut frame_input = polled?;
    frame_input.media = media_state;
    frame_input.incoming_toast = pending_toasts.pop_front();
    frame_input.removed_os_toast_id = pending_os_removals.pop_front();
    let pre_clock = state.wrist.visible.then(&clock_fn);
    state.tick_with_clock(&frame_input, cfg, pre_clock, cmd_buffer);
    let clock_key = match pre_clock {
        Some(clock) => clock,
        None if state.wrist.visible => {
            let clock = clock_fn();
            state.wrist.last_clock_key = Some(clock);
            clock
        }
        None => WallClockKey::default(),
    };
    Ok(clock_key)
}
