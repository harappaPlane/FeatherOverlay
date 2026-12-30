use crate::types::{MAX_WRIST_TOASTS, ToastKind, WRIST_TOAST_VISIBLE_SLOTS};

use super::toast_list::{WristToastEntry, WristToastList};

impl WristToastList {
    fn clamp_scroll(&mut self) {
        let max = self.max_scroll();
        if self.scroll_row > max {
            self.scroll_row = max;
        }
    }

    fn remove_at(&mut self, idx: usize) -> Option<WristToastEntry> {
        if idx >= self.len {
            return None;
        }
        let removed = self.items[idx]?;
        for i in idx..self.len - 1 {
            self.items[i] = self.items[i + 1];
        }
        self.items[self.len - 1] = None;
        self.len -= 1;
        self.clamp_scroll();
        Some(removed)
    }

    /// Dismisses the card at `visible_slot` (`0..3`) and returns the removed entry.
    pub fn dismiss_visible_slot_entry(&mut self, visible_slot: usize) -> Option<WristToastEntry> {
        if visible_slot >= WRIST_TOAST_VISIBLE_SLOTS {
            return None;
        }
        self.remove_at(self.scroll_row + visible_slot)
    }

    /// Dismisses the card at `visible_slot` (`0..3`). Returns `true` if removed.
    pub fn dismiss_visible_slot(&mut self, visible_slot: usize) -> bool {
        self.dismiss_visible_slot_entry(visible_slot).is_some()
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

    /// Collects all Windows OS toast ids, clears the list, and returns the count.
    pub fn clear_all_os_ids(&mut self, out: &mut [u32; MAX_WRIST_TOASTS]) -> usize {
        let mut count = 0;
        for item in &self.items[..self.len] {
            if let Some(entry) = item
                && let ToastKind::Windows { os_id } = entry.toast.kind
            {
                out[count] = os_id;
                count += 1;
            }
        }
        self.items = [None; MAX_WRIST_TOASTS];
        self.len = 0;
        self.scroll_row = 0;
        count
    }

    /// Removes the first queued Windows toast matching `os_id`.
    pub fn remove_by_os_id(&mut self, os_id: u32) -> bool {
        for idx in 0..self.len {
            if let Some(entry) = self.items[idx]
                && let ToastKind::Windows { os_id: found } = entry.toast.kind
                && found == os_id
            {
                return self.remove_at(idx).is_some();
            }
        }
        false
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
