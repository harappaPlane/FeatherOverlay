use domain::{Language, ToastKind, WRIST_TOAST_VISIBLE_SLOTS, WristToastEntry, WristToastHit};

use super::WristToastRenderSnapshot;
use super::format::fingerprint_card;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SlotKey {
    id: u32,
    kind: ToastKind,
    elapsed_min: u64,
}

impl SlotKey {
    fn from_entry(entry: WristToastEntry, now_ms: u64) -> Self {
        let elapsed_min = now_ms.saturating_sub(entry.received_at_ms) / 60_000;
        let bucket = if elapsed_min < 60 {
            elapsed_min
        } else {
            60 + (elapsed_min / 60).min(99)
        };
        Self {
            id: entry.id,
            kind: entry.toast.kind,
            elapsed_min: bucket,
        }
    }
}

/// Owned redraw cache key for the toast satellite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WristToastRenderKey {
    entries: [Option<SlotKey>; WRIST_TOAST_VISIBLE_SLOTS],
    cards: [u64; WRIST_TOAST_VISIBLE_SLOTS],
    total_count: usize,
    scroll_row: usize,
    hovered: Option<WristToastHit>,
    pressed: Option<WristToastHit>,
    language: Language,
}

impl WristToastRenderKey {
    pub(super) fn from_snapshot(snap: &WristToastRenderSnapshot<'_>) -> Self {
        let mut entries = [None; WRIST_TOAST_VISIBLE_SLOTS];
        let mut cards = [0u64; WRIST_TOAST_VISIBLE_SLOTS];
        for slot in 0..WRIST_TOAST_VISIBLE_SLOTS {
            entries[slot] = snap.entries[slot].map(|entry| SlotKey::from_entry(entry, snap.now_ms));
            cards[slot] = fingerprint_card(snap.windows_cards[slot]);
        }
        Self {
            entries,
            cards,
            total_count: snap.total_count,
            scroll_row: snap.scroll_row,
            hovered: snap.hovered,
            pressed: snap.pressed,
            language: snap.language,
        }
    }
}
