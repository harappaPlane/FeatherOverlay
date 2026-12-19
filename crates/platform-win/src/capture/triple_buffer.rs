use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

pub use crate::capture::delayed_release::{DEFAULT_DELAY_FRAMES, DelayedReleaseQueue};
pub use crate::capture::triple_core::TripleBufferCore;
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

/// Computes the lock-free write slot index in `0..3` that collides with neither
/// `latest_ready` nor `displaying`.
///
/// When `latest_ready != displaying`, returns the unique remaining slot
/// `3 - latest_ready - displaying`. When they are equal, advances to
/// `(latest_ready + 1) % 3`.
#[must_use]
pub const fn pick_write_index(latest_ready: usize, displaying: usize) -> usize {
    let latest = latest_ready % 3;
    let disp = displaying % 3;
    if latest == disp {
        (latest + 1) % 3
    } else {
        3 - latest - disp
    }
}

/// Computes the minimum nanosecond interval between captured frames for `capture_fps`.
#[must_use]
pub const fn capture_interval_ns(capture_fps: u32) -> u64 {
    let fps = if capture_fps == 0 { 1 } else { capture_fps };
    1_000_000_000 / (fps as u64)
}

/// Pure, testable state machine for lock-free triple-buffer slot selection,
/// `capture_fps` throttling, and dynamic resize detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TripleBufferState {
    latest_ready: usize,
    displaying: usize,
    dirty: bool,
    width: u32,
    height: u32,
    capture_fps: u32,
    last_copy_ns: Option<u64>,
}

impl TripleBufferState {
    /// Creates a new triple-buffer state for a texture of `(width, height)` at `capture_fps`.
    #[must_use]
    pub fn new(width: u32, height: u32, capture_fps: u32) -> Self {
        Self {
            latest_ready: 0,
            displaying: 0,
            dirty: false,
            width,
            height,
            capture_fps: capture_fps.max(1),
            last_copy_ns: None,
        }
    }

    /// Updates the target capture FPS used for throttling in `FrameArrived`.
    pub fn set_capture_fps(&mut self, fps: u32) {
        self.capture_fps = fps.max(1);
    }

    /// Returns the configured capture FPS.
    #[must_use]
    pub const fn capture_fps(&self) -> u32 {
        self.capture_fps
    }

    /// Returns the current buffer dimensions `(width, height)`.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns `true` if `now_ns` has passed the `capture_fps` throttle interval
    /// since the previous copy (or if no frame has been copied yet).
    #[must_use]
    pub fn should_capture(&self, now_ns: u64) -> bool {
        match self.last_copy_ns {
            None => true,
            Some(prev) => now_ns.saturating_sub(prev) >= capture_interval_ns(self.capture_fps),
        }
    }

    /// Returns `true` when the incoming frame size differs from the current slot size.
    #[must_use]
    pub const fn needs_resize(&self, width: u32, height: u32) -> bool {
        width != self.width || height != self.height
    }

    /// Returns the next safe write slot index that avoids both `latest_ready` and `displaying`.
    #[must_use]
    pub const fn next_write_index(&self) -> usize {
        pick_write_index(self.latest_ready, self.displaying)
    }

    /// Records that the producer finished writing `write_idx` at `now_ns`.
    pub fn commit_write(&mut self, write_idx: usize, now_ns: u64) {
        self.latest_ready = write_idx % 3;
        self.dirty = true;
        self.last_copy_ns = Some(now_ns);
    }

    /// Resets slot indices and records new dimensions after a buffer reallocation.
    pub fn apply_resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.latest_ready = 0;
        self.displaying = 0;
        self.dirty = false;
    }

    /// Acquires the latest completed frame index for display if `dirty` is set.
    pub fn acquire_for_display(&mut self) -> Option<usize> {
        if !self.dirty {
            return None;
        }
        self.dirty = false;
        self.displaying = self.latest_ready;
        Some(self.displaying)
    }

    /// Returns the current `(latest_ready, displaying, dirty)` tuple.
    #[must_use]
    pub const fn indices(&self) -> (usize, usize, bool) {
        (self.latest_ready, self.displaying, self.dirty)
    }
}

/// GPU-backed triple buffer storing 3 `BGRA8` `ID3D11Texture2D` slots for
/// lock-free WGC producer / OpenVR consumer handoff via [`TripleBufferCore`].
pub(crate) struct TripleBufferSlot {
    pub(crate) core: TripleBufferCore,
    pub(crate) textures: [ID3D11Texture2D; 3],
    pub(crate) width: u32,
    pub(crate) height: u32,
}

// SAFETY: `ID3D11Texture2D` is free-threaded on a multithread-protected D3D11 device,
// and slot ownership is coordinated by the single-atomic SPSC `TripleBufferCore`.
unsafe impl Send for TripleBufferSlot {}
unsafe impl Sync for TripleBufferSlot {}

impl TripleBufferSlot {
    /// Allocates 3 `BGRA8` shader-resource textures of `(width, height)`.
    pub(crate) fn new(d3d: &D3dContext, width: u32, height: u32) -> PlatformResult<Self> {
        if width == 0 || height == 0 {
            return Err(PlatformError::InvalidArgument(
                "triple buffer dimensions must be non-zero",
            ));
        }
        let t0 = d3d.create_bgra8_texture(width, height, None)?;
        let t1 = d3d.create_bgra8_texture(width, height, None)?;
        let t2 = d3d.create_bgra8_texture(width, height, None)?;
        Ok(Self {
            core: TripleBufferCore::new(),
            textures: [t0, t1, t2],
            width,
            height,
        })
    }

    /// Producer: slot index exclusively owned for writing (see [`TripleBufferCore::write_index`]).
    #[must_use]
    pub(crate) fn write_index(&self) -> usize {
        self.core.write_index()
    }

    /// Producer: publishes the written slot (see [`TripleBufferCore::commit_write`]).
    pub(crate) fn commit_write(&self) -> usize {
        self.core.commit_write()
    }

    /// Consumer: acquires the latest published slot (see [`TripleBufferCore::acquire_display`]).
    pub(crate) fn acquire_display(&self) -> Option<usize> {
        self.core.acquire_display()
    }
}
