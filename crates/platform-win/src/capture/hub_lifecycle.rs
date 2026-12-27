use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use arc_swap::ArcSwap;

use crate::capture::hub_core::{CaptureHubCore, MonitorEntry, WindowAttachment};
use crate::capture::hub_types::{HubSession, HubSlot, MAX_HUB_WINDOWS, window_bit};
use crate::error::{PlatformError, PlatformResult};

impl<S: HubSession, T: HubSlot> CaptureHubCore<S, T> {
    /// Stops all active sessions and retires their slots into the deferred release queue.
    pub fn stop_all(&mut self) {
        self.windows = [None; MAX_HUB_WINDOWS];
        for idx in 0..self.sessions.len() {
            if let Some(entry) = self.sessions[idx].take() {
                self.retire_entry(entry);
            }
        }
    }

    /// Drops all active sessions, window bindings, and queued delayed releases immediately.
    ///
    /// Intended for device-lost teardown after `ClearOverlayTexture` and before recreating D3D11.
    pub fn clear_all_immediately(&mut self) {
        self.windows = [None; MAX_HUB_WINDOWS];
        for slot in &mut self.sessions {
            let _ = slot.take();
        }
        let _ = self.delayed_release.drain_all();
    }

    pub(crate) fn restart_closed_session<F>(
        &mut self,
        idx: usize,
        wid: usize,
        fps: u32,
        start_session: F,
    ) -> PlatformResult<()>
    where
        F: FnOnce(isize, Arc<AtomicU32>, Arc<AtomicBool>) -> PlatformResult<(S, Arc<ArcSwap<T>>)>,
    {
        let hmonitor = self.sessions[idx]
            .as_ref()
            .map(|e| e.hmonitor)
            .ok_or(PlatformError::MonitorLost)?;
        let mut max_fps = fps;
        for (i, att) in self.windows.iter().enumerate() {
            if i != wid
                && let Some(a) = att
                && a.hmonitor == hmonitor
            {
                max_fps = max_fps.max(a.requested_fps);
            }
        }
        let old_mask = if let Some(old) = self.sessions[idx].take() {
            let m = old.window_mask;
            self.retire_entry(old);
            m
        } else {
            0
        };
        let capture_fps = Arc::new(AtomicU32::new(max_fps));
        let paused = Arc::clone(&self.paused);
        match start_session(hmonitor, Arc::clone(&capture_fps), paused) {
            Ok((new_session, new_slot_store)) => {
                self.sessions[idx] = Some(MonitorEntry {
                    hmonitor,
                    session: new_session,
                    active_display_slot: None,
                    slot_store: new_slot_store,
                    last_texture_index: None,
                    capture_fps,
                    window_mask: old_mask | window_bit(wid as u8),
                });
                self.windows[wid] = Some(WindowAttachment {
                    hmonitor,
                    requested_fps: fps,
                });
                Ok(())
            }
            Err(err) => {
                self.clear_windows_for_hmonitor(hmonitor);
                Err(err)
            }
        }
    }

    fn clear_windows_for_hmonitor(&mut self, hmonitor: isize) {
        for att in &mut self.windows {
            if att.is_some_and(|a| a.hmonitor == hmonitor) {
                *att = None;
            }
        }
    }

    pub(crate) fn retire_entry(&mut self, mut entry: MonitorEntry<S, T>) {
        // Drop WGC session first so producer callbacks cease before retiring slots.
        drop(entry.session);
        let current = entry.slot_store.load_full();
        if let Some(prev) = entry.active_display_slot.take() {
            let same = Arc::ptr_eq(&prev, &current);
            self.delayed_release.push(self.last_frame_index, prev);
            if !same {
                self.delayed_release.push(self.last_frame_index, current);
            }
        } else {
            self.delayed_release.push(self.last_frame_index, current);
        }
    }

    pub(crate) fn find_session_index(&self, hmonitor: isize) -> Option<usize> {
        self.sessions
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|e| e.hmonitor == hmonitor))
    }

    pub(crate) fn is_entry_unhealthy(&self, idx: usize) -> bool {
        self.sessions[idx]
            .as_ref()
            .is_some_and(|e| e.session.is_monitor_closed() || e.session.is_start_failed())
    }

    pub(crate) fn sync_effective_fps(&self, hmonitor: isize) {
        let Some(idx) = self.find_session_index(hmonitor) else {
            return;
        };
        let mut max_fps = 1u32;
        for att in self.windows.iter().flatten() {
            if att.hmonitor == hmonitor {
                max_fps = max_fps.max(att.requested_fps);
            }
        }
        if let Some(entry) = self.sessions[idx].as_ref() {
            entry.capture_fps.store(max_fps, Ordering::Relaxed);
        }
    }
}
