use crate::types::{MAX_WRIST_TOASTS, ToastKind, WRIST_TOAST_VISIBLE_SLOTS, WristToast};

/// A queued toast with a monotonically assigned id (for stable card identity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WristToastEntry {
    pub id: u32,
    pub toast: WristToast,
    pub received_at_ms: u64,
}

/// Fixed-capacity FIFO ring buffer of wrist toast notifications (zero allocations).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WristToastList {
    pub(super) items: [Option<WristToastEntry>; MAX_WRIST_TOASTS],
    pub(super) len: usize,
    pub(super) scroll_row: usize,
    next_id: u32,
}

impl WristToastList {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: [None; MAX_WRIST_TOASTS],
            len: 0,
            scroll_row: 0,
            next_id: 0,
        }
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[must_use]
    pub const fn scroll_row(&self) -> usize {
        self.scroll_row
    }

    #[must_use]
    pub const fn max_scroll(&self) -> usize {
        self.len.saturating_sub(WRIST_TOAST_VISIBLE_SLOTS)
    }

    #[must_use]
    pub const fn visible_count(&self) -> usize {
        if self.len < WRIST_TOAST_VISIBLE_SLOTS {
            self.len
        } else {
            WRIST_TOAST_VISIBLE_SLOTS
        }
    }

    #[must_use]
    pub fn entry_at(&self, idx: usize) -> Option<WristToastEntry> {
        if idx < self.len {
            self.items[idx]
        } else {
            None
        }
    }

    #[must_use]
    pub fn visible_entries(&self) -> [Option<WristToastEntry>; WRIST_TOAST_VISIBLE_SLOTS] {
        let mut out = [None; WRIST_TOAST_VISIBLE_SLOTS];
        for (slot, cell) in out.iter_mut().enumerate() {
            *cell = self.entry_at(self.scroll_row + slot);
        }
        out
    }

    /// Pushes a new toast at the front, evicting the oldest entry when full.
    pub fn push(&mut self, toast: WristToast) {
        self.push_at(toast, 0);
    }

    /// Pushes a new toast at the front with its receipt timestamp, replacing any
    /// existing Windows toast with the same OS id.
    pub fn push_at(&mut self, toast: WristToast, now_ms: u64) {
        if let ToastKind::Windows { os_id } = toast.kind {
            self.remove_by_os_id(os_id);
        }
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let entry = WristToastEntry {
            id: self.next_id,
            toast,
            received_at_ms: now_ms,
        };
        for i in (1..MAX_WRIST_TOASTS).rev() {
            self.items[i] = self.items[i - 1];
        }
        self.items[0] = Some(entry);
        self.scroll_row = 0;
        self.len = (self.len + 1).min(MAX_WRIST_TOASTS);
    }
}
