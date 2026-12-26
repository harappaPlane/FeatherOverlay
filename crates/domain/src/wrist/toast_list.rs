use crate::types::{MAX_WRIST_TOASTS, WRIST_TOAST_VISIBLE_SLOTS, WristToast};

/// A queued toast with a monotonically assigned id (for stable card identity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WristToastEntry {
    pub id: u32,
    pub toast: WristToast,
}

/// Fixed-capacity FIFO ring buffer of wrist toast notifications (zero allocations).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WristToastList {
    items: [Option<WristToastEntry>; MAX_WRIST_TOASTS],
    len: usize,
    scroll_row: usize,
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
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let entry = WristToastEntry {
            id: self.next_id,
            toast,
        };
        for i in (1..MAX_WRIST_TOASTS).rev() {
            self.items[i] = self.items[i - 1];
        }
        self.items[0] = Some(entry);
        self.scroll_row = 0;
        self.len = (self.len + 1).min(MAX_WRIST_TOASTS);
    }

    /// Dismisses the card at `visible_slot` (`0..3`). Returns `true` if removed.
    pub fn dismiss_visible_slot(&mut self, visible_slot: usize) -> bool {
        if visible_slot >= WRIST_TOAST_VISIBLE_SLOTS {
            return false;
        }
        let idx = self.scroll_row + visible_slot;
        if idx >= self.len {
            return false;
        }
        for i in idx..self.len - 1 {
            self.items[i] = self.items[i + 1];
        }
        self.items[self.len - 1] = None;
        self.len -= 1;
        let max = self.max_scroll();
        if self.scroll_row > max {
            self.scroll_row = max;
        }
        true
    }

    /// Clears all queued toasts. Returns `true` if the list was non-empty.
    pub fn clear_all(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        self.items = [None; MAX_WRIST_TOASTS];
        self.len = 0;
        self.scroll_row = 0;
        true
    }

    /// Moves the scroll row by `delta_rows`, clamped to `0..=max_scroll()`.
    /// Returns `true` if `scroll_row` actually changed.
    pub fn scroll_by(&mut self, delta_rows: i32) -> bool {
        let prev = self.scroll_row;
        let max = self.max_scroll();
        let next = (prev as i64 + i64::from(delta_rows)).clamp(0, max as i64) as usize;
        self.scroll_row = next;
        next != prev
    }
}
