use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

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
use crate::capture::triple_buffer::{CaptureSlot, TripleBufferSlot};
use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

/// Active Windows Graphics Capture session and free-threaded frame pool bound to
/// a single monitor `HMONITOR`.
///
/// Field drop order is strictly `session -> frame_pool -> item` after explicit
/// shutdown in [`Drop`].
pub struct WgcSession {
    stopped: Arc<AtomicBool>,
    monitor_closed: Arc<AtomicBool>,
    frame_arrived_token: Option<EventRegistrationToken>,
    closed_token: Option<EventRegistrationToken>,
    session: Option<GraphicsCaptureSession>,
    frame_pool: Option<Direct3D11CaptureFramePool>,
    item: GraphicsCaptureItem,
}

impl WgcSession {
    /// Creates and starts a WGC capture session for `hmonitor`, returning the
    /// active session and its shared lock-free [`ArcSwap<CaptureSlot>`].
    pub(crate) fn start(
        d3d: &D3dContext,
        hmonitor: isize,
        capture_fps: Arc<AtomicU32>,
        paused: Arc<AtomicBool>,
    ) -> PlatformResult<(Self, Arc<ArcSwap<CaptureSlot>>)> {
        let monitor_closed = Arc::new(AtomicBool::new(false));
        let slot_store = Arc::new(ArcSwap::from_pointee(CaptureSlot::pending()));
        let session = Self::start_into(
            d3d,
            hmonitor,
            capture_fps,
            paused,
            monitor_closed,
            Arc::clone(&slot_store),
        )?;
        Ok((session, slot_store))
    }

    /// Creates and starts a WGC capture session writing its ready triple buffer and
    /// monitor-closed status into caller-provided shared atomics (safe for background startup).
    pub(crate) fn start_into(
        d3d: &D3dContext,
        hmonitor: isize,
        capture_fps: Arc<AtomicU32>,
        paused: Arc<AtomicBool>,
        monitor_closed: Arc<AtomicBool>,
        slot_store: Arc<ArcSwap<CaptureSlot>>,
    ) -> PlatformResult<Self> {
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

        let triple = TripleBufferSlot::new(d3d, width, height)?;
        slot_store.store(Arc::new(CaptureSlot::ready(triple)));

        // Construct RAII guard immediately so any fallible step below cleans up
        // already-created WinRT objects and event registrations in `Drop`.
        let mut wgc = Self {
            stopped: Arc::new(AtomicBool::new(false)),
            monitor_closed,
            frame_arrived_token: None,
            closed_token: None,
            session: None,
            frame_pool: None,
            item,
        };

        let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            d3d.winrt_device(),
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            initial_size,
        )
        .map_err(|err| PlatformError::wgc("CreateFreeThreaded", err))?;
        wgc.frame_pool = Some(frame_pool);

        let session = wgc
            .frame_pool
            .as_ref()
            .expect("frame_pool initialized")
            .CreateCaptureSession(&wgc.item)
            .map_err(|err| PlatformError::wgc("CreateCaptureSession", err))?;
        wgc.session = Some(session);

        let session_ref = wgc.session.as_ref().expect("session initialized");
        session_ref
            .SetIsCursorCaptureEnabled(true)
            .map_err(|err| PlatformError::wgc("SetIsCursorCaptureEnabled", err))?;
        // Windows 11+ hides the yellow capture border; older Windows 10 builds may reject this.
        if let Err(err) = session_ref.SetIsBorderRequired(false) {
            log::debug!("[capture] SetIsBorderRequired(false) failed: {err}");
        }

        let closed_flag = Arc::clone(&wgc.monitor_closed);
        let closed_token = wgc
            .item
            .Closed(
                &TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
                    closed_flag.store(true, Ordering::Release);
                    Ok(())
                }),
            )
            .map_err(|err| PlatformError::wgc("GraphicsCaptureItem::Closed", err))?;
        wgc.closed_token = Some(closed_token);

        let frame_arrived_token = register_frame_arrived(
            wgc.frame_pool.as_ref().expect("frame_pool initialized"),
            FrameSink {
                d3d: d3d.clone(),
                capture_fps,
                slot_store,
                stopped: Arc::clone(&wgc.stopped),
                paused,
            },
        )?;
        wgc.frame_arrived_token = Some(frame_arrived_token);

        wgc.session
            .as_ref()
            .expect("session initialized")
            .StartCapture()
            .map_err(|err| PlatformError::wgc("StartCapture", err))?;

        Ok(wgc)
    }

    /// Returns `true` if `GraphicsCaptureItem::Closed` has fired (monitor disconnected).
    #[must_use]
    pub fn is_monitor_closed(&self) -> bool {
        self.monitor_closed.load(Ordering::Acquire)
    }
}

impl Drop for WgcSession {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(session) = self.session.as_ref()
            && let Err(err) = session.Close()
        {
            log::debug!("[capture] GraphicsCaptureSession::Close failed during teardown: {err}");
        }
        if let (Some(pool), Some(token)) =
            (self.frame_pool.as_ref(), self.frame_arrived_token.take())
            && let Err(err) = pool.RemoveFrameArrived(token)
        {
            log::debug!("[capture] RemoveFrameArrived failed during teardown: {err}");
        }
        if let Some(pool) = self.frame_pool.as_ref()
            && let Err(err) = pool.Close()
        {
            log::debug!(
                "[capture] Direct3D11CaptureFramePool::Close failed during teardown: {err}"
            );
        }
        if let Some(token) = self.closed_token.take()
            && let Err(err) = self.item.RemoveClosed(token)
        {
            log::debug!(
                "[capture] GraphicsCaptureItem::RemoveClosed failed during teardown: {err}"
            );
        }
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
