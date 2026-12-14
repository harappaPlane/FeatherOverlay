pub mod delayed_release;
mod frame_handler;
pub mod frame_pool;
pub mod triple_buffer;

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use arc_swap::ArcSwap;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::capture::frame_pool::WgcSession;
use crate::capture::triple_buffer::{DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, TripleBufferSlot};
use crate::d3d::D3dContext;
use crate::error::PlatformResult;

/// Handle to the latest captured D3D11 texture acquired by the main thread.
///
/// Holds an [`Arc<TripleBufferSlot>`] alive so the underlying COM texture cannot
/// be freed while being submitted to OpenVR.
pub struct CapturedTexture {
    slot: Arc<TripleBufferSlot>,
    texture_index: usize,
}

impl CapturedTexture {
    /// Returns a reference to the acquired `ID3D11Texture2D`.
    #[must_use]
    pub fn texture(&self) -> &ID3D11Texture2D {
        &self.slot.textures[self.texture_index]
    }

    /// Returns the raw COM pointer suitable for OpenVR `Texture_t::handle`.
    #[must_use]
    pub fn raw_ptr(&self) -> *mut c_void {
        D3dContext::texture_raw_ptr(self.texture())
    }

    /// Returns the captured frame dimensions `(width, height)`.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.slot.width, self.slot.height)
    }

    /// Returns the slot index (`0..3`) currently being displayed.
    #[must_use]
    pub const fn texture_index(&self) -> usize {
        self.texture_index
    }
}

/// High-level Windows Graphics Capture controller owning the D3D11 context,
/// active WGC session, lock-free triple buffer, and deferred GPU drop queue.
pub struct WgcCapturer {
    d3d: D3dContext,
    session: Option<WgcSession>,
    slot_store: Option<Arc<ArcSwap<TripleBufferSlot>>>,
    pending_retired: Arc<Mutex<Vec<Arc<TripleBufferSlot>>>>,
    delayed_release: DelayedReleaseQueue<Arc<TripleBufferSlot>>,
    capture_fps: Arc<AtomicU32>,
    current_hmonitor: Option<isize>,
    last_frame_index: u64,
}

impl WgcCapturer {
    /// Creates a new `WgcCapturer` wrapping an initialized [`D3dContext`].
    #[must_use]
    pub fn new(d3d: D3dContext, capture_fps: u32) -> Self {
        Self {
            d3d,
            session: None,
            slot_store: None,
            pending_retired: Arc::new(Mutex::new(Vec::new())),
            delayed_release: DelayedReleaseQueue::new(DEFAULT_DELAY_FRAMES),
            capture_fps: Arc::new(AtomicU32::new(capture_fps.max(1))),
            current_hmonitor: None,
            last_frame_index: 0,
        }
    }

    /// Returns a reference to the owned [`D3dContext`].
    #[must_use]
    pub fn d3d(&self) -> &D3dContext {
        &self.d3d
    }

    /// Starts capturing the specified monitor `hmonitor`.
    pub fn start_monitor(&mut self, hmonitor: isize) -> PlatformResult<()> {
        self.stop();

        let (session, slot_store) = WgcSession::start(
            &self.d3d,
            hmonitor,
            Arc::clone(&self.capture_fps),
            Arc::clone(&self.pending_retired),
        )?;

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

    /// Stops the active WGC session and retires its triple buffer into the
    /// deferred release queue.
    pub fn stop(&mut self) {
        self.session = None;
        if let Some(store) = self.slot_store.take() {
            let old = store.load_full();
            self.delayed_release.push(self.last_frame_index, old);
        }
        self.drain_worker_retired(self.last_frame_index);
    }

    /// Acquires the latest completed frame from the triple buffer if a new frame
    /// has arrived since the last call.
    #[must_use]
    pub fn try_acquire_latest_texture(&mut self) -> Option<CapturedTexture> {
        let store = self.slot_store.as_ref()?;
        let slot = store.load_full();
        if !slot.dirty.swap(false, Ordering::AcqRel) {
            return None;
        }
        let next_idx = slot.latest_ready_idx.load(Ordering::Acquire);
        slot.displaying_idx.store(next_idx, Ordering::Release);
        Some(CapturedTexture {
            slot,
            texture_index: next_idx,
        })
    }

    /// Moves any resize-retired slots from the WGC callback into the deferred
    /// release queue and drops slots older than `delay_frames`.
    pub fn recycle_delayed_releases(&mut self, current_frame: u64) -> usize {
        self.last_frame_index = current_frame;
        self.drain_worker_retired(current_frame);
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

    /// Tears down all GPU/WGC resources, recreates [`D3dContext`], and restarts
    /// capture on `hmonitor` (or the previously captured monitor if `None`).
    pub fn recover_device(&mut self, hmonitor: Option<isize>) -> PlatformResult<()> {
        let target = hmonitor.or(self.current_hmonitor);
        self.session = None;
        self.slot_store = None;
        self.drain_worker_retired(self.last_frame_index);
        let _ = self.delayed_release.drain_all();

        self.d3d = D3dContext::new()?;
        if let Some(mon) = target {
            self.start_monitor(mon)?;
        }
        Ok(())
    }

    fn drain_worker_retired(&mut self, current_frame: u64) {
        if let Ok(mut retired) = self.pending_retired.lock() {
            for old in retired.drain(..) {
                self.delayed_release.push(current_frame, old);
            }
        }
    }
}
