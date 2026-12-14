use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use arc_swap::ArcSwap;
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::core::{IInspectable, Interface};

use crate::capture::triple_buffer::{TripleBufferSlot, capture_interval_ns};
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

/// Returns `true` while `now_ns` is still inside the `1 / fps` throttle window
/// that started at `last_copy_ns`. Never throttles before the first copy.
#[must_use]
pub fn is_frame_throttled(last_copy_ns: Option<u64>, now_ns: u64, fps: u32) -> bool {
    last_copy_ns.is_some_and(|prev| now_ns.saturating_sub(prev) < capture_interval_ns(fps))
}

/// Returns `true` if a WGC source surface can be `CopyResource`'d into a
/// destination slot: identical dimensions and `DXGI_FORMAT_B8G8R8A8_UNORM`.
#[must_use]
pub fn is_surface_compatible(
    src_width: u32,
    src_height: u32,
    src_format: DXGI_FORMAT,
    dst_width: u32,
    dst_height: u32,
) -> bool {
    src_width == dst_width && src_height == dst_height && src_format == DXGI_FORMAT_B8G8R8A8_UNORM
}

/// Shared handles captured by the `FrameArrived` closure.
pub(crate) struct FrameSink {
    pub d3d: D3dContext,
    pub capture_fps: Arc<AtomicU32>,
    pub slot_store: Arc<ArcSwap<TripleBufferSlot>>,
    pub pending_retired: Arc<Mutex<Vec<Arc<TripleBufferSlot>>>>,
    pub has_retired: Arc<AtomicBool>,
}

/// Producer-only state serialized by a `Mutex` (guarantees single producer).
struct ProducerState {
    epoch: Instant,
    last_copy_ns: Option<u64>,
}

/// Calls `Direct3D11CaptureFrame::Close` on every exit path.
struct FrameGuard(Direct3D11CaptureFrame);

impl Drop for FrameGuard {
    fn drop(&mut self) {
        let _ = self.0.Close();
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
            let Ok(frame) = pool.TryGetNextFrame() else {
                return Ok(());
            };
            let guard = FrameGuard(frame);
            process_frame(&sink, pool, &guard.0, &mut state);
            drop(guard);
            Ok(())
        });

    frame_pool
        .FrameArrived(&handler)
        .map_err(|err| PlatformError::wgc("FrameArrived", err))
}

fn process_frame(
    sink: &FrameSink,
    pool: &Direct3D11CaptureFramePool,
    frame: &Direct3D11CaptureFrame,
    state: &mut ProducerState,
) {
    let now_ns = state.epoch.elapsed().as_nanos() as u64;
    let fps = sink.capture_fps.load(Ordering::Relaxed);
    if is_frame_throttled(state.last_copy_ns, now_ns, fps) {
        return;
    }

    let Ok(size) = frame.ContentSize() else {
        return;
    };
    let (Ok(content_w), Ok(content_h)) = (u32::try_from(size.Width), u32::try_from(size.Height))
    else {
        return;
    };
    if content_w == 0 || content_h == 0 {
        return;
    }

    let Ok(surface) = frame.Surface() else { return };
    let Ok(access) = surface.cast::<IDirect3DDxgiInterfaceAccess>() else {
        return;
    };
    // SAFETY: `GetInterface` returns an AddRef'd `ID3D11Texture2D` for the capture surface.
    let Ok(src_tex) = (unsafe { access.GetInterface::<ID3D11Texture2D>() }) else {
        return;
    };
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: `desc` is a valid, writable `D3D11_TEXTURE2D_DESC`.
    unsafe { src_tex.GetDesc(&mut desc) };

    let mut slot = sink.slot_store.load_full();
    if (content_w, content_h) != (slot.width, slot.height) {
        // Only swap to a new-size slot once the pool was recreated; on failure the
        // size mismatch persists so the next frame retries `Recreate`.
        let recreated = pool.Recreate(
            sink.d3d.winrt_device(),
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            SizeInt32 {
                Width: size.Width,
                Height: size.Height,
            },
        );
        if recreated.is_err() {
            return;
        }
        let Ok(resized) = TripleBufferSlot::new(&sink.d3d, content_w, content_h) else {
            return;
        };
        let new_arc = Arc::new(resized);
        let old_arc = sink.slot_store.swap(Arc::clone(&new_arc));
        let mut retired = sink
            .pending_retired
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        retired.push(old_arc);
        sink.has_retired.store(true, Ordering::Release);
        drop(retired);
        slot = new_arc;
    }

    // Frames from the pre-Recreate pool keep the old size: skip them without
    // touching `last_copy_ns` so the first new-size frame copies immediately.
    if !is_surface_compatible(
        desc.Width,
        desc.Height,
        desc.Format,
        slot.width,
        slot.height,
    ) {
        return;
    }

    let write_idx = slot.write_index();
    // SAFETY: `d3d` has `ID3D11Multithread` protection enabled and size/format were verified.
    unsafe {
        sink.d3d
            .context()
            .CopyResource(&slot.textures[write_idx], &src_tex);
        sink.d3d.context().Flush();
    }
    slot.commit_write();
    state.last_copy_ns = Some(now_ns);
}
