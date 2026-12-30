use std::sync::Arc;

use crate::capture::WgcCapturer;
use crate::d3d::D3dContext;
use crate::error::PlatformResult;

impl WgcCapturer {
    /// Stops the active WGC session and retires its active display triple buffer
    /// into the deferred release queue.
    pub fn stop(&mut self) {
        self.session = None;
        self.current_hmonitor = None;
        let retired_active = self.active_display_slot.take();
        if let Some(prev) = retired_active.as_ref() {
            self.delayed_release
                .push(self.last_frame_index, Arc::clone(prev));
        }
        if let Some(store) = self.slot_store.take() {
            let old = store.load_full();
            let already_pushed = retired_active
                .as_ref()
                .is_some_and(|prev| Arc::ptr_eq(prev, &old));
            if !already_pushed {
                self.delayed_release.push(self.last_frame_index, old);
            }
        }
    }

    /// Tears down all GPU/WGC resources and recreates [`D3dContext`] without
    /// starting monitor capture yet.
    pub fn recreate_d3d_device(&mut self) -> PlatformResult<()> {
        self.session = None;
        self.current_hmonitor = None;
        self.slot_store = None;
        self.active_display_slot = None;
        let _ = self.delayed_release.drain_all();
        self.d3d = match D3dContext::new_on_adapter(self.preferred_adapter) {
            Ok(d3d) => d3d,
            Err(err) if self.preferred_adapter.is_some() => {
                log::warn!(
                    "[d3d] preferred adapter recreation failed ({err}); using default adapter"
                );
                D3dContext::new()?
            }
            Err(err) => return Err(err),
        };
        Ok(())
    }

    /// Tears down all GPU/WGC resources, recreates [`D3dContext`], and restarts
    /// capture on `hmonitor` (or the previously captured monitor if `None`).
    pub fn recover_device(&mut self, hmonitor: Option<isize>) -> PlatformResult<()> {
        let target = hmonitor.or(self.current_hmonitor);
        self.recreate_d3d_device()?;
        if let Some(mon) = target {
            self.start_monitor(mon)?;
        }
        Ok(())
    }
}
