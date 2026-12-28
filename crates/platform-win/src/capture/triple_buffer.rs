use std::sync::Arc;

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

pub use crate::capture::delayed_release::{DEFAULT_DELAY_FRAMES, DelayedReleaseQueue};
pub use crate::capture::triple_core::TripleBufferCore;
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

/// Pending-or-ready wrapper around a [`TripleBufferSlot`] so `MonitorCaptureHub` can publish
/// a monitor entry immediately while WGC initializes its textures on a background thread.
#[derive(Clone)]
pub(crate) struct CaptureSlot(pub(crate) Option<Arc<TripleBufferSlot>>);

impl CaptureSlot {
    pub(crate) const fn pending() -> Self {
        Self(None)
    }

    pub(crate) fn ready(slot: TripleBufferSlot) -> Self {
        Self(Some(Arc::new(slot)))
    }

    pub(crate) fn as_triple(&self) -> Option<&Arc<TripleBufferSlot>> {
        self.0.as_ref()
    }

    pub(crate) fn acquire_display(&self) -> Option<usize> {
        self.0.as_ref()?.acquire_display()
    }
}

/// Computes the minimum nanosecond interval between captured frames for `capture_fps`.
#[must_use]
pub const fn capture_interval_ns(capture_fps: u32) -> u64 {
    let fps = if capture_fps == 0 { 1 } else { capture_fps };
    1_000_000_000 / (fps as u64)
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
