use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use arc_swap::ArcSwap;
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::core::{IInspectable, Interface};

use crate::capture::triple_buffer::{TripleBufferSlot, capture_interval_ns};
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

pub(crate) fn register_frame_arrived(
    frame_pool: &Direct3D11CaptureFramePool,
    d3d: D3dContext,
    capture_fps: Arc<AtomicU32>,
    slot_store: Arc<ArcSwap<TripleBufferSlot>>,
    pending_retired: Arc<Mutex<Vec<Arc<TripleBufferSlot>>>>,
) -> PlatformResult<EventRegistrationToken> {
    let last_copy = Mutex::new(None::<Instant>);
    let handler =
        TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |pool_opt, _| {
            let Some(pool) = pool_opt else { return Ok(()) };
            let Ok(frame) = pool.TryGetNextFrame() else {
                return Ok(());
            };
            if should_skip_frame(&last_copy, capture_fps.load(Ordering::Relaxed)) {
                return Ok(());
            }
            process_frame(&d3d, pool, &frame, &slot_store, &pending_retired);
            Ok(())
        });

    frame_pool
        .FrameArrived(&handler)
        .map_err(|err| PlatformError::wgc("FrameArrived", err))
}

fn should_skip_frame(last_copy: &Mutex<Option<Instant>>, fps: u32) -> bool {
    let now = Instant::now();
    let min_interval_ns = capture_interval_ns(fps);
    if let Ok(mut guard) = last_copy.lock() {
        if let Some(prev) = *guard
            && (now.saturating_duration_since(prev).as_nanos() as u64) < min_interval_ns
        {
            return true;
        }
        *guard = Some(now);
    }
    false
}

fn process_frame(
    d3d: &D3dContext,
    pool: &Direct3D11CaptureFramePool,
    frame: &Direct3D11CaptureFrame,
    slot_store: &ArcSwap<TripleBufferSlot>,
    pending_retired: &Mutex<Vec<Arc<TripleBufferSlot>>>,
) {
    let Ok(size) = frame.ContentSize() else {
        return;
    };
    let (Ok(new_w), Ok(new_h)) = (u32::try_from(size.Width), u32::try_from(size.Height)) else {
        return;
    };
    if new_w == 0 || new_h == 0 {
        return;
    }

    let mut slot = slot_store.load_full();
    if slot.width != new_w || slot.height != new_h {
        let Ok(resized) = TripleBufferSlot::new(d3d, new_w, new_h) else {
            return;
        };
        let new_arc = Arc::new(resized);
        let old_arc = slot_store.swap(Arc::clone(&new_arc));
        if let Ok(mut retired) = pending_retired.lock() {
            retired.push(old_arc);
        }
        let _ = pool.Recreate(
            d3d.winrt_device(),
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            SizeInt32 {
                Width: size.Width,
                Height: size.Height,
            },
        );
        slot = new_arc;
    }

    let Ok(surface) = frame.Surface() else { return };
    let Ok(access) = surface.cast::<IDirect3DDxgiInterfaceAccess>() else {
        return;
    };
    // SAFETY: `GetInterface` returns an AddRef'd `ID3D11Texture2D` for the capture surface.
    let Ok(src_tex) = (unsafe { access.GetInterface::<ID3D11Texture2D>() }) else {
        return;
    };

    let write_idx = slot.next_write_index();
    // SAFETY: `d3d` has `ID3D11Multithread` protection enabled and textures have matching size.
    unsafe {
        d3d.context()
            .CopyResource(&slot.textures[write_idx], &src_tex);
        d3d.context().Flush();
    }
    slot.latest_ready_idx.store(write_idx, Ordering::Release);
    slot.dirty.store(true, Ordering::Release);
}
