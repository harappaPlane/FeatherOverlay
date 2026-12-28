use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use arc_swap::ArcSwap;
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool};
use windows::core::IInspectable;

pub use crate::capture::frame_compat::{
    is_frame_throttled, is_surface_compatible, needs_subresource_copy, should_skip_frame,
};
use crate::capture::frame_process::process_frame;
use crate::capture::triple_buffer::TripleBufferSlot;
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

/// Shared handles captured by the `FrameArrived` closure.
pub(crate) struct FrameSink {
    pub d3d: D3dContext,
    pub capture_fps: Arc<AtomicU32>,
    pub slot_store: Arc<ArcSwap<TripleBufferSlot>>,
    pub stopped: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
}

/// Producer-only state serialized by a `Mutex` (guarantees single producer).
pub(crate) struct ProducerState {
    pub(crate) epoch: Instant,
    pub(crate) last_copy_ns: Option<u64>,
}

/// Calls `Direct3D11CaptureFrame::Close` on every exit path.
pub(crate) struct FrameGuard(pub(crate) Direct3D11CaptureFrame);

impl Drop for FrameGuard {
    fn drop(&mut self) {
        if let Err(err) = self.0.Close() {
            log::warn!("[capture] Direct3D11CaptureFrame::Close failed: {err}");
        }
    }
}

pub(crate) fn register_frame_arrived(
    frame_pool: &Direct3D11CaptureFramePool,
    sink: FrameSink,
) -> PlatformResult<EventRegistrationToken> {
    let producer = Mutex::new(ProducerState {
        epoch: Instant::now(),
        last_copy_ns: None,
    });
    let handler =
        TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |pool_opt, _| {
            let Some(pool) = pool_opt else { return Ok(()) };
            let mut state = producer.lock().unwrap_or_else(PoisonError::into_inner);
            let mut latest: Option<FrameGuard> = None;
            while let Ok(frame) = pool.TryGetNextFrame() {
                // Replacing `latest` immediately drops (and `Close()`s) any older frame.
                latest = Some(FrameGuard(frame));
            }
            let Some(guard) = latest else {
                return Ok(());
            };
            if sink.stopped.load(Ordering::Acquire) || sink.paused.load(Ordering::Acquire) {
                drop(guard);
                return Ok(());
            }
            process_frame(&sink, pool, guard, &mut state);
            Ok(())
        });
    frame_pool
        .FrameArrived(&handler)
        .map_err(|err| PlatformError::wgc("FrameArrived", err))
}
