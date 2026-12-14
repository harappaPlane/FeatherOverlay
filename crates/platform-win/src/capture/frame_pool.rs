use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use arc_swap::ArcSwap;
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::IInspectable;

use crate::capture::frame_handler::{FrameSink, register_frame_arrived};
use crate::capture::triple_buffer::TripleBufferSlot;
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

/// Active Windows Graphics Capture session and free-threaded frame pool bound to
/// a single monitor `HMONITOR`.
pub struct WgcSession {
    item: GraphicsCaptureItem,
    frame_pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    frame_arrived_token: EventRegistrationToken,
    closed_token: EventRegistrationToken,
    monitor_closed: Arc<AtomicBool>,
}

impl WgcSession {
    /// Creates and starts a WGC capture session for `hmonitor`, returning the
    /// active session and its shared lock-free [`ArcSwap<TripleBufferSlot>`].
    pub fn start(
        d3d: &D3dContext,
        hmonitor: isize,
        capture_fps: Arc<AtomicU32>,
        pending_retired: Arc<Mutex<Vec<Arc<TripleBufferSlot>>>>,
        has_retired: Arc<AtomicBool>,
    ) -> PlatformResult<(Self, Arc<ArcSwap<TripleBufferSlot>>)> {
        let item = create_capture_item_for_monitor(hmonitor)?;
        let initial_size = item
            .Size()
            .map_err(|err| PlatformError::wgc("GraphicsCaptureItem::Size", err))?;

        let width = u32::try_from(initial_size.Width).unwrap_or(0);
        let height = u32::try_from(initial_size.Height).unwrap_or(0);
        if width == 0 || height == 0 {
            return Err(PlatformError::InvalidArgument(
                "captured monitor reported zero dimensions",
            ));
        }

        let slot_store = Arc::new(ArcSwap::from(Arc::new(TripleBufferSlot::new(
            d3d, width, height,
        )?)));

        let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            d3d.winrt_device(),
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            initial_size,
        )
        .map_err(|err| PlatformError::wgc("CreateFreeThreaded", err))?;

        let session = frame_pool
            .CreateCaptureSession(&item)
            .map_err(|err| PlatformError::wgc("CreateCaptureSession", err))?;

        session
            .SetIsCursorCaptureEnabled(true)
            .map_err(|err| PlatformError::wgc("SetIsCursorCaptureEnabled", err))?;
        // Windows 11+ hides the yellow capture border; ignore error on older Windows 10 builds.
        let _ = session.SetIsBorderRequired(false);

        let monitor_closed = Arc::new(AtomicBool::new(false));
        let closed_flag = Arc::clone(&monitor_closed);
        let closed_token = item
            .Closed(
                &TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
                    closed_flag.store(true, Ordering::Release);
                    Ok(())
                }),
            )
            .map_err(|err| PlatformError::wgc("GraphicsCaptureItem::Closed", err))?;

        let frame_arrived_token = register_frame_arrived(
            &frame_pool,
            FrameSink {
                d3d: d3d.clone(),
                capture_fps,
                slot_store: Arc::clone(&slot_store),
                pending_retired,
                has_retired,
            },
        )?;

        session
            .StartCapture()
            .map_err(|err| PlatformError::wgc("StartCapture", err))?;

        let wgc = Self {
            item,
            frame_pool,
            session,
            frame_arrived_token,
            closed_token,
            monitor_closed,
        };
        Ok((wgc, slot_store))
    }

    /// Returns `true` if `GraphicsCaptureItem::Closed` has fired (monitor disconnected).
    #[must_use]
    pub fn is_monitor_closed(&self) -> bool {
        self.monitor_closed.load(Ordering::Acquire)
    }
}

impl Drop for WgcSession {
    fn drop(&mut self) {
        let _ = self.frame_pool.RemoveFrameArrived(self.frame_arrived_token);
        let _ = self.item.RemoveClosed(self.closed_token);
        let _ = self.session.Close();
        let _ = self.frame_pool.Close();
    }
}

fn create_capture_item_for_monitor(hmonitor: isize) -> PlatformResult<GraphicsCaptureItem> {
    if hmonitor == 0 {
        return Err(PlatformError::InvalidArgument(
            "hmonitor handle must be non-null",
        ));
    }
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
        .map_err(|err| PlatformError::wgc("factory<IGraphicsCaptureItemInterop>", err))?;
    // SAFETY: `hmonitor` is a valid Win32 `HMONITOR` handle obtained from `EnumDisplayMonitors`.
    unsafe { interop.CreateForMonitor(HMONITOR(hmonitor as *mut c_void)) }
        .map_err(|err| PlatformError::wgc("CreateForMonitor", err))
}
