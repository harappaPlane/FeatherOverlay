use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use crate::error::{PlatformError, PlatformResult};

/// Enables Per-Monitor DPI Awareness V2 for the current process.
///
/// Must be called as early as possible at startup so that `EnumDisplayMonitors`,
/// `GetSystemMetrics(SM_*VIRTUALSCREEN)`, and `SendInput` operate in physical
/// virtual-desktop coordinates without mixed-DPI distortion.
///
/// If DPI awareness was already configured via the application manifest or an
/// earlier call, Windows returns `E_ACCESSDENIED` (`ERROR_ACCESS_DENIED`), which
/// is treated as success.
pub fn enable_per_monitor_dpi_awareness_v2() -> PlatformResult<()> {
    // SAFETY: `SetProcessDpiAwarenessContext` takes a predefined pseudo-handle
    // constant and has no pointer aliasing or lifetime hazards.
    let res = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    match res {
        Ok(()) => Ok(()),
        Err(err) if err.code() == E_ACCESSDENIED => Ok(()),
        Err(err) => Err(PlatformError::win32("SetProcessDpiAwarenessContext", err)),
    }
}
