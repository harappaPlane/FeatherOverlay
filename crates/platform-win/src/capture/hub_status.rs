use domain::MAX_MONITORS;

use crate::capture::hub::MonitorCaptureHub;

impl MonitorCaptureHub {
    /// Returns the number of retired slots awaiting deferred release.
    #[must_use]
    pub fn delayed_release_len(&self) -> usize {
        self.core.delayed_release_len()
    }

    /// Pauses or resumes GPU frame copies across all capture sessions.
    pub fn set_all_paused(&self, paused: bool) {
        self.core.set_all_paused(paused);
    }

    /// Returns `true` when all capture sessions are paused.
    #[must_use]
    pub fn is_all_paused(&self) -> bool {
        self.core.is_all_paused()
    }

    /// Returns `true` if any active session reported `GraphicsCaptureItem::Closed`.
    #[must_use]
    pub fn has_closed_monitor(&self) -> bool {
        self.core.has_closed_monitor()
    }

    /// Returns all `HMONITOR` handles whose capture session reported `Closed`.
    #[must_use]
    pub fn closed_hmonitors(&self) -> [Option<isize>; MAX_MONITORS] {
        self.core.closed_hmonitors()
    }

    /// Returns `true` if `hmonitor` has a live (non-closed) capture session.
    #[must_use]
    pub fn has_active_session_for(&self, hmonitor: isize) -> bool {
        self.core.has_active_session_for(hmonitor)
    }

    /// Returns the number of currently active monitor capture sessions.
    #[must_use]
    pub fn active_session_count(&self) -> usize {
        self.core.active_session_count()
    }

    /// Returns the number of windows referencing `hmonitor`.
    #[must_use]
    pub fn ref_count_for(&self, hmonitor: isize) -> usize {
        self.core.ref_count_for(hmonitor)
    }

    /// Returns the effective (maximum) capture FPS for `hmonitor`, if active.
    #[must_use]
    pub fn effective_fps_for(&self, hmonitor: isize) -> Option<u32> {
        self.core.effective_fps_for(hmonitor)
    }

    /// Returns the `HMONITOR` attached to `window_id`, if any.
    #[must_use]
    pub fn window_hmonitor(&self, window_id: u8) -> Option<isize> {
        self.core.window_hmonitor(window_id)
    }

    /// Returns the individual requested FPS for `window_id`, if attached.
    #[must_use]
    pub fn window_fps(&self, window_id: u8) -> Option<u32> {
        self.core.window_fps(window_id)
    }

    /// Returns `true` if the underlying D3D11 device has been removed or reset.
    #[must_use]
    pub fn is_device_lost(&self) -> bool {
        self.d3d.is_device_lost()
    }
}
