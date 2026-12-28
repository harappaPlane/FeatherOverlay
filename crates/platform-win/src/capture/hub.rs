use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use arc_swap::ArcSwap;
use domain::MAX_MONITORS;

use crate::capture::async_session::{AsyncSession, SessionStarter};
use crate::capture::captured_texture::CapturedTexture;
use crate::capture::frame_pool::WgcSession;
use crate::capture::triple_buffer::CaptureSlot;
use crate::d3d::D3dContext;
use crate::error::PlatformResult;

pub use crate::capture::hub_core::CaptureHubCore;
pub use crate::capture::hub_types::{
    AcquiredSlot, HubFrameUpdate, HubSession, HubSlot, MAX_HUB_WINDOWS,
};

impl HubSession for WgcSession {
    fn is_monitor_closed(&self) -> bool {
        WgcSession::is_monitor_closed(self)
    }
}

impl HubSlot for CaptureSlot {
    fn acquire_display(&self) -> Option<usize> {
        CaptureSlot::acquire_display(self)
    }
}

/// Multi-window Windows Graphics Capture hub sharing one asynchronously started WGC session
/// and lock-free triple buffer per `HMONITOR` with strict single-consumer synchronization.
///
/// Field drop order is strictly `core` -> `starter` -> `d3d` so all sessions are cancelled,
/// the worker thread is joined (dropping any in-flight WinRT objects), and `D3dContext` drops last.
pub struct MonitorCaptureHub {
    pub(crate) core: CaptureHubCore<AsyncSession<WgcSession>, CaptureSlot>,
    starter: SessionStarter,
    preferred_adapter: Option<u32>,
    pub(crate) d3d: D3dContext,
}

impl MonitorCaptureHub {
    /// Creates an empty capture hub (0 active WGC sessions, 0 GPU capture load).
    #[must_use]
    pub fn new(d3d: D3dContext) -> Self {
        Self {
            core: CaptureHubCore::new(),
            starter: SessionStarter::new(),
            preferred_adapter: None,
            d3d,
        }
    }

    /// Returns a reference to the owned [`D3dContext`].
    #[must_use]
    pub fn d3d(&self) -> &D3dContext {
        &self.d3d
    }

    /// Sets the optional DXGI adapter index preferred when recreating the D3D11 device.
    pub fn set_preferred_adapter(&mut self, adapter_index: Option<u32>) {
        self.preferred_adapter = adapter_index;
    }

    /// Returns the preferred DXGI adapter index used for device recreation.
    #[must_use]
    pub const fn preferred_adapter(&self) -> Option<u32> {
        self.preferred_adapter
    }

    /// Attaches `window_id` (`0..8`) to `hmonitor` at requested `fps` without blocking
    /// the main loop on WinRT WGC initialization.
    pub fn attach_window(
        &mut self,
        window_id: u8,
        hmonitor: isize,
        fps: u32,
    ) -> PlatformResult<()> {
        let d3d = &self.d3d;
        let starter = &self.starter;
        self.core
            .attach_window_with(window_id, hmonitor, fps, |hmon, capture_fps, paused| {
                let slot_store = Arc::new(ArcSwap::from_pointee(CaptureSlot::pending()));
                let monitor_closed = Arc::new(AtomicBool::new(false));
                let d3d_worker = d3d.clone();
                let slot_worker = Arc::clone(&slot_store);
                let closed_worker = Arc::clone(&monitor_closed);
                let session = starter.spawn_session(monitor_closed, move |_cancelled| {
                    WgcSession::start_into(
                        &d3d_worker,
                        hmon,
                        capture_fps,
                        paused,
                        closed_worker,
                        slot_worker,
                    )
                });
                Ok((session, slot_store))
            })
    }

    /// Detaches `window_id`, automatically restoring remaining windows' max FPS
    /// or stopping the WGC session and retiring slots when reference count hits 0.
    pub fn detach_window(&mut self, window_id: u8) {
        self.core.detach_window(window_id);
    }

    /// Updates `window_id`'s individual requested FPS and refreshes its monitor's max FPS.
    pub fn set_window_fps(&mut self, window_id: u8, fps: u32) {
        self.core.set_window_fps(window_id, fps);
    }

    /// Polls all active monitors once per tick, returning fixed-size updates (0 allocs).
    #[must_use]
    pub fn poll_updates(&mut self) -> [Option<HubFrameUpdate>; MAX_MONITORS] {
        let raw = self.core.poll_updates();
        let mut out = [const { None }; MAX_MONITORS];
        for (dst, src) in out.iter_mut().zip(raw) {
            if let Some(upd) = src
                && let Some(tb) = upd.texture.slot.as_triple()
            {
                *dst = Some(HubFrameUpdate {
                    hmonitor: upd.hmonitor,
                    texture: CapturedTexture::new(Arc::clone(tb), upd.texture.texture_index),
                    window_mask: upd.window_mask,
                    resized: upd.resized,
                });
            }
        }
        out
    }

    /// Returns the latest already-acquired texture for `window_id` without advancing
    /// the triple buffer (for initial draw after attaching to an active monitor).
    #[must_use]
    pub fn latest_texture_for_window(&self, window_id: u8) -> Option<CapturedTexture> {
        let s = self.core.latest_slot_for_window(window_id)?;
        let tb = s.slot.as_triple()?;
        Some(CapturedTexture::new(Arc::clone(tb), s.texture_index))
    }

    /// Drops retired GPU slots older than `delay_frames` from their retirement frame.
    pub fn recycle_delayed_releases(&mut self, current_frame: u64) -> usize {
        self.core.recycle_delayed_releases(current_frame)
    }

    /// Stops all WGC sessions and retires their slots into `delayed_release`.
    pub fn stop_all(&mut self) {
        self.core.stop_all();
    }

    /// Tears down all GPU/WGC resources immediately, drains pending startup jobs,
    /// and recreates [`D3dContext`].
    pub fn recreate_d3d_device(&mut self) -> PlatformResult<()> {
        self.core.clear_all_immediately();
        self.starter.drain_pending();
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
}
