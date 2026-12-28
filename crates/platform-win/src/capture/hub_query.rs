use std::sync::Arc;
use std::sync::atomic::Ordering;

use domain::MAX_MONITORS;

use crate::capture::hub_core::CaptureHubCore;
use crate::capture::hub_types::{
    AcquiredSlot, HubFrameUpdate, HubSession, HubSlot, MAX_HUB_WINDOWS,
};

impl<S: HubSession, T: HubSlot> CaptureHubCore<S, T> {
    /// Single-consumer per-tick poll across all active monitors (zero heap allocation
    /// in steady state).
    ///
    /// Calls `acquire_display()` at most once per active `HMONITOR`. When a slot advances
    /// or resizes (`!Arc::ptr_eq`), emits one [`HubFrameUpdate`] carrying the `window_mask`
    /// of every window referencing that monitor so all sharing windows submit synchronously.
    /// On resize, the previous `active_display_slot` is pushed to `delayed_release`.
    #[must_use]
    pub fn poll_updates(&mut self) -> [Option<HubFrameUpdate<AcquiredSlot<T>>>; MAX_MONITORS] {
        let mut updates = [const { None }; MAX_MONITORS];
        let mut count = 0;
        for entry in self.sessions.iter_mut().flatten() {
            let slot_guard = entry.slot_store.load();
            let Some(next_idx) = slot_guard.acquire_display() else {
                continue;
            };
            let slot = Arc::clone(&*slot_guard);
            let resized = match &entry.active_display_slot {
                Some(prev) if Arc::ptr_eq(prev, &slot) => false,
                Some(_) => {
                    if let Some(prev) = entry.active_display_slot.replace(Arc::clone(&slot)) {
                        self.delayed_release.push(self.last_frame_index, prev);
                    }
                    true
                }
                None => {
                    entry.active_display_slot = Some(Arc::clone(&slot));
                    false
                }
            };
            entry.last_texture_index = Some(next_idx);
            updates[count] = Some(HubFrameUpdate {
                hmonitor: entry.hmonitor,
                texture: AcquiredSlot {
                    slot,
                    texture_index: next_idx,
                },
                window_mask: entry.window_mask,
                resized,
            });
            count += 1;
        }
        updates
    }

    /// Returns the currently displayed slot for `window_id` without advancing the
    /// triple-buffer consumer state (used for initial draw when a new window attaches
    /// to an already-running monitor).
    #[must_use]
    pub fn latest_slot_for_window(&self, window_id: u8) -> Option<AcquiredSlot<T>> {
        let wid = usize::from(window_id);
        if wid >= MAX_HUB_WINDOWS {
            return None;
        }
        let hmonitor = self.windows[wid]?.hmonitor;
        let idx = self.find_session_index(hmonitor)?;
        let entry = self.sessions[idx].as_ref()?;
        let slot = entry.active_display_slot.as_ref()?;
        let texture_index = entry.last_texture_index?;
        Some(AcquiredSlot {
            slot: Arc::clone(slot),
            texture_index,
        })
    }

    /// Drops retired GPU slots older than `delay_frames` from their retirement frame.
    pub fn recycle_delayed_releases(&mut self, current_frame: u64) -> usize {
        self.last_frame_index = current_frame;
        self.delayed_release.recycle(current_frame)
    }

    /// Returns the number of retired slots currently awaiting deferred release.
    #[must_use]
    pub fn delayed_release_len(&self) -> usize {
        self.delayed_release.len()
    }

    /// Pauses or resumes GPU frame copies across all active and future capture sessions.
    pub fn set_all_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    /// Returns `true` when all capture sessions are paused.
    #[must_use]
    pub fn is_all_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    /// Returns `true` if any active session reported `GraphicsCaptureItem::Closed`.
    #[must_use]
    pub fn has_closed_monitor(&self) -> bool {
        self.sessions
            .iter()
            .flatten()
            .any(|e| e.session.is_monitor_closed())
    }

    /// Returns all `HMONITOR` handles whose capture session reported `Closed`.
    #[must_use]
    pub fn closed_hmonitors(&self) -> [Option<isize>; MAX_MONITORS] {
        let mut out = [None; MAX_MONITORS];
        let mut count = 0;
        for entry in self.sessions.iter().flatten() {
            if entry.session.is_monitor_closed() {
                out[count] = Some(entry.hmonitor);
                count += 1;
            }
        }
        out
    }

    /// Returns `true` if `hmonitor` has a live (non-closed, non-failed) capture session.
    #[must_use]
    pub fn has_active_session_for(&self, hmonitor: isize) -> bool {
        self.find_session_index(hmonitor).is_some_and(|idx| {
            self.sessions[idx]
                .as_ref()
                .is_some_and(|e| !e.session.is_monitor_closed() && !e.session.is_start_failed())
        })
    }

    /// Returns the number of currently active monitor capture sessions.
    #[must_use]
    pub fn active_session_count(&self) -> usize {
        self.sessions.iter().flatten().count()
    }

    /// Returns the number of windows currently referencing `hmonitor`.
    #[must_use]
    pub fn ref_count_for(&self, hmonitor: isize) -> usize {
        self.find_session_index(hmonitor)
            .and_then(|idx| self.sessions[idx].as_ref())
            .map_or(0, |e| e.window_mask.count_ones() as usize)
    }

    /// Returns the effective (maximum) capture FPS for `hmonitor`, if active.
    #[must_use]
    pub fn effective_fps_for(&self, hmonitor: isize) -> Option<u32> {
        let idx = self.find_session_index(hmonitor)?;
        let entry = self.sessions[idx].as_ref()?;
        Some(entry.capture_fps.load(Ordering::Relaxed))
    }

    /// Returns the `HMONITOR` attached to `window_id`, if any.
    #[must_use]
    pub fn window_hmonitor(&self, window_id: u8) -> Option<isize> {
        self.windows
            .get(usize::from(window_id))
            .and_then(|att| att.map(|a| a.hmonitor))
    }

    /// Returns the individual requested FPS for `window_id`, if attached.
    #[must_use]
    pub fn window_fps(&self, window_id: u8) -> Option<u32> {
        self.windows
            .get(usize::from(window_id))
            .and_then(|att| att.map(|a| a.requested_fps))
    }
}
