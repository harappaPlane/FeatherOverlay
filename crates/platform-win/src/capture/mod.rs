mod captured_texture;
pub mod delayed_release;
pub mod frame_handler;
pub mod frame_pool;
pub mod triple_buffer;
pub mod triple_core;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use arc_swap::ArcSwap;

pub use crate::capture::captured_texture::CapturedTexture;
use crate::capture::frame_pool::WgcSession;
use crate::capture::triple_buffer::{DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, TripleBufferSlot};
use crate::d3d::D3dContext;
use crate::error::PlatformResult;

/// High-level Windows Graphics Capture controller owning the active WGC session,
/// lock-free triple buffer, deferred GPU drop queue, and D3D11 context.
///
/// `d3d` is declared LAST so all WGC/GPU textures and slots drop before `D3dContext`.
pub struct WgcCapturer {
    session: Option<WgcSession>,
    slot_store: Option<Arc<ArcSwap<TripleBufferSlot>>>,
    active_display_slot: Option<Arc<TripleBufferSlot>>,
    delayed_release: DelayedReleaseQueue<Arc<TripleBufferSlot>>,
    capture_fps: Arc<AtomicU32>,
    paused: Arc<AtomicBool>,
    current_hmonitor: Option<isize>,
    last_frame_index: u64,
    preferred_adapter: Option<u32>,
    d3d: D3dContext,
}

impl WgcCapturer {
    /// Creates a new `WgcCapturer` wrapping an initialized [`D3dContext`].
    #[must_use]
    pub fn new(d3d: D3dContext, capture_fps: u32) -> Self {
        Self {
            session: None,
            slot_store: None,
            active_display_slot: None,
            delayed_release: DelayedReleaseQueue::new(DEFAULT_DELAY_FRAMES),
            capture_fps: Arc::new(AtomicU32::new(capture_fps.max(1))),
            paused: Arc::new(AtomicBool::new(false)),
            current_hmonitor: None,
            last_frame_index: 0,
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

    /// Starts capturing the specified monitor `hmonitor`.
    pub fn start_monitor(&mut self, hmonitor: isize) -> PlatformResult<()> {
        self.stop();

        let capture_fps = Arc::clone(&self.capture_fps);
        let paused = Arc::clone(&self.paused);
        let (session, slot_store) = WgcSession::start(&self.d3d, hmonitor, capture_fps, paused)?;

        self.slot_store = Some(slot_store);
        self.session = Some(session);
        self.current_hmonitor = Some(hmonitor);
        Ok(())
    }

    /// Switches capture to a different monitor `hmonitor`, retiring the previous
    /// triple buffer into the deferred release queue.
    pub fn switch_monitor(&mut self, hmonitor: isize) -> PlatformResult<()> {
        self.start_monitor(hmonitor)
    }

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

    /// Acquires the latest completed frame from the triple buffer if a new frame
    /// has arrived since the last call (single consumer; zero heap allocations on steady state).
    ///
    /// When the consumer switches to a newly resized slot, the previously displayed
    /// slot is queued into `delayed_release` starting from `self.last_frame_index`
    /// so OpenVR never sees a 0-frame GPU Use-After-Free.
    #[must_use]
    pub fn try_acquire_latest_texture(&mut self) -> Option<CapturedTexture> {
        let store = self.slot_store.as_ref()?;
        let slot_guard = store.load();
        let next_idx = slot_guard.acquire_display()?;
        let slot = Arc::clone(&*slot_guard);
        match &self.active_display_slot {
            Some(prev) if Arc::ptr_eq(prev, &slot) => {}
            Some(_) => {
                if let Some(prev) = self.active_display_slot.replace(Arc::clone(&slot)) {
                    self.delayed_release.push(self.last_frame_index, prev);
                }
            }
            None => {
                self.active_display_slot = Some(Arc::clone(&slot));
            }
        }
        Some(CapturedTexture::new(slot, next_idx))
    }

    /// Drops deferred GPU slots older than `delay_frames` from their retirement frame.
    pub fn recycle_delayed_releases(&mut self, current_frame: u64) -> usize {
        self.last_frame_index = current_frame;
        self.delayed_release.recycle(current_frame)
    }

    /// Returns `true` if the active monitor's `GraphicsCaptureItem::Closed` event fired.
    #[must_use]
    pub fn is_monitor_closed(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(WgcSession::is_monitor_closed)
    }

    /// Returns `true` if the underlying D3D11 device has been removed or reset.
    #[must_use]
    pub fn is_device_lost(&self) -> bool {
        self.d3d.is_device_lost()
    }

    /// Updates the `capture_fps` throttle applied inside the WGC `FrameArrived` callback.
    pub fn set_capture_fps(&self, fps: u32) {
        self.capture_fps.store(fps.max(1), Ordering::Relaxed);
    }

    /// Pauses or resumes WGC GPU copies while keeping the capture session alive.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    /// Returns `true` while WGC frame copies are paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    /// Returns the current `capture_fps` throttle setting.
    #[must_use]
    pub fn capture_fps(&self) -> u32 {
        self.capture_fps.load(Ordering::Relaxed)
    }

    /// Returns the dimensions of the active triple buffer, if capturing.
    #[must_use]
    pub fn current_size(&self) -> Option<(u32, u32)> {
        let store = self.slot_store.as_ref()?;
        let slot = store.load();
        Some((slot.width, slot.height))
    }

    /// Returns the `HMONITOR` currently being captured, if any.
    #[must_use]
    pub const fn current_hmonitor(&self) -> Option<isize> {
        self.current_hmonitor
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
                eprintln!(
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
