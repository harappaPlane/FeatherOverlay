use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};

use arc_swap::ArcSwap;
use domain::MAX_MONITORS;

use crate::capture::delayed_release::{DEFAULT_DELAY_FRAMES, DelayedReleaseQueue};
use crate::capture::hub_types::{HubSession, HubSlot, MAX_HUB_WINDOWS, window_bit};
use crate::error::{PlatformError, PlatformResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WindowAttachment {
    pub(crate) hmonitor: isize,
    pub(crate) requested_fps: u32,
}

/// Active capture entry shared across all windows referencing the same `HMONITOR`.
///
/// Field drop order ensures `session` stops producing before any `Arc<T>` slot drops.
pub(crate) struct MonitorEntry<S: HubSession, T: HubSlot> {
    pub(crate) hmonitor: isize,
    pub(crate) session: S,
    pub(crate) active_display_slot: Option<Arc<T>>,
    pub(crate) slot_store: Arc<ArcSwap<T>>,
    pub(crate) last_texture_index: Option<usize>,
    pub(crate) capture_fps: Arc<AtomicU32>,
    pub(crate) window_mask: u8,
}

/// Hardware-independent single-consumer capture hub core managing per-`HMONITOR`
/// reference-counted sessions, max-FPS synchronization, and 3-frame deferred release.
///
/// Field drop order ensures all `sessions` drop before `delayed_release`.
pub struct CaptureHubCore<S: HubSession, T: HubSlot> {
    pub(crate) sessions: [Option<MonitorEntry<S, T>>; MAX_MONITORS],
    pub(crate) delayed_release: DelayedReleaseQueue<Arc<T>>,
    pub(crate) windows: [Option<WindowAttachment>; MAX_HUB_WINDOWS],
    pub(crate) paused: Arc<AtomicBool>,
    pub(crate) last_frame_index: u64,
}

impl<S: HubSession, T: HubSlot> Default for CaptureHubCore<S, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: HubSession, T: HubSlot> CaptureHubCore<S, T> {
    /// Creates an empty hub core with [`DEFAULT_DELAY_FRAMES`] (3 frames) deferred release.
    #[must_use]
    pub fn new() -> Self {
        Self::with_delay_frames(DEFAULT_DELAY_FRAMES)
    }

    /// Creates an empty hub core with a custom deferred release frame count.
    #[must_use]
    pub fn with_delay_frames(delay_frames: u64) -> Self {
        Self {
            sessions: [const { None }; MAX_MONITORS],
            delayed_release: DelayedReleaseQueue::new(delay_frames),
            windows: [None; MAX_HUB_WINDOWS],
            paused: Arc::new(AtomicBool::new(false)),
            last_frame_index: 0,
        }
    }

    /// Attaches `window_id` (`0..8`) to `hmonitor` with individual requested `fps`.
    ///
    /// Reuses an existing healthy session for `hmonitor` (syncing its FPS to the
    /// maximum across referencing windows), or starts a new session via `start_session`.
    /// Re-attaching a window to a different monitor detaches it from the previous one first.
    pub fn attach_window_with<F>(
        &mut self,
        window_id: u8,
        hmonitor: isize,
        fps: u32,
        start_session: F,
    ) -> PlatformResult<()>
    where
        F: FnOnce(isize, Arc<AtomicU32>, Arc<AtomicBool>) -> PlatformResult<(S, Arc<ArcSwap<T>>)>,
    {
        let wid = usize::from(window_id);
        if wid >= MAX_HUB_WINDOWS {
            return Err(PlatformError::InvalidArgument("window_id must be in 0..8"));
        }
        if hmonitor == 0 {
            return Err(PlatformError::InvalidArgument(
                "hmonitor handle must be non-null",
            ));
        }
        let fps = fps.max(1);

        if let Some(prev) = self.windows[wid]
            && prev.hmonitor != hmonitor
        {
            self.detach_window(window_id);
        }

        if let Some(idx) = self.find_session_index(hmonitor) {
            if self.is_entry_unhealthy(idx) {
                return self.restart_closed_session(idx, wid, fps, start_session);
            }
            if let Some(entry) = self.sessions[idx].as_mut() {
                entry.window_mask |= window_bit(window_id);
            }
            self.windows[wid] = Some(WindowAttachment {
                hmonitor,
                requested_fps: fps,
            });
            self.sync_effective_fps(hmonitor);
            return Ok(());
        }

        let free_idx = self.sessions.iter().position(Option::is_none).ok_or(
            PlatformError::InvalidArgument("maximum active monitor sessions reached"),
        )?;
        let capture_fps = Arc::new(AtomicU32::new(fps));
        let paused = Arc::clone(&self.paused);
        let (session, slot_store) = start_session(hmonitor, Arc::clone(&capture_fps), paused)?;
        self.sessions[free_idx] = Some(MonitorEntry {
            hmonitor,
            session,
            active_display_slot: None,
            slot_store,
            last_texture_index: None,
            capture_fps,
            window_mask: window_bit(window_id),
        });
        self.windows[wid] = Some(WindowAttachment {
            hmonitor,
            requested_fps: fps,
        });
        Ok(())
    }

    /// Detaches `window_id` from its monitor.
    ///
    /// If other windows remain on the same monitor, effective capture FPS automatically
    /// reverts to the maximum of the remaining windows. If reference count reaches 0,
    /// the session is dropped immediately and its slots are deduplicated into `delayed_release`.
    pub fn detach_window(&mut self, window_id: u8) {
        let wid = usize::from(window_id);
        if wid >= MAX_HUB_WINDOWS {
            return;
        }
        let Some(att) = self.windows[wid].take() else {
            return;
        };
        let Some(idx) = self.find_session_index(att.hmonitor) else {
            return;
        };
        let mask_empty = if let Some(entry) = self.sessions[idx].as_mut() {
            entry.window_mask &= !window_bit(window_id);
            entry.window_mask == 0
        } else {
            false
        };
        if mask_empty {
            if let Some(entry) = self.sessions[idx].take() {
                self.retire_entry(entry);
            }
        } else {
            self.sync_effective_fps(att.hmonitor);
        }
    }

    /// Updates `window_id`'s individual requested FPS and immediately refreshes
    /// its shared monitor's effective (maximum) capture FPS.
    pub fn set_window_fps(&mut self, window_id: u8, fps: u32) {
        let wid = usize::from(window_id);
        if wid >= MAX_HUB_WINDOWS {
            return;
        }
        let Some(att) = self.windows[wid].as_mut() else {
            return;
        };
        att.requested_fps = fps.max(1);
        let hmonitor = att.hmonitor;
        self.sync_effective_fps(hmonitor);
    }
}
