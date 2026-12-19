use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    GetThreadDpiAwarenessContext, SetProcessDpiAwarenessContext,
};

use crate::error::{PlatformError, PlatformResult};

/// Returns `true` if the current thread's DPI awareness context is PMv2.
#[must_use]
pub fn is_current_thread_pmv2() -> bool {
    // SAFETY: Both APIs operate on the current thread's DPI context pseudo-handle
    // and have no aliasing or lifetime hazards.
    unsafe {
        let ctx = GetThreadDpiAwarenessContext();
        AreDpiAwarenessContextsEqual(ctx, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).as_bool()
    }
}

/// Enables Per-Monitor DPI Awareness V2 for the current process.
///
/// Must be called as early as possible at startup so that `EnumDisplayMonitors`,
/// `GetSystemMetrics(SM_*VIRTUALSCREEN)`, and `SendInput` operate in physical
/// virtual-desktop coordinates without mixed-DPI distortion.
///
/// If DPI awareness was already configured via the application manifest or an
/// earlier call, Windows returns `E_ACCESSDENIED` (`ERROR_ACCESS_DENIED`), which
/// is treated as success only when the thread is already verified as PMv2.
pub fn enable_per_monitor_dpi_awareness_v2() -> PlatformResult<()> {
    // SAFETY: `SetProcessDpiAwarenessContext` takes a predefined pseudo-handle
    // constant and has no pointer aliasing or lifetime hazards.
    let res = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    match res {
        Ok(()) => Ok(()),
        Err(err) if err.code() == E_ACCESSDENIED => {
            if is_current_thread_pmv2() {
                Ok(())
            } else {
                Err(PlatformError::win32(
                    "SetProcessDpiAwarenessContext(non-PMv2)",
                    err,
                ))
            }
        }
        Err(err) => Err(PlatformError::win32("SetProcessDpiAwarenessContext", err)),
    }
}
