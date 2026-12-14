use std::sync::atomic::{AtomicBool, Ordering};

use platform_win::{PlatformError, PlatformResult};
use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Returns `true` when graceful shutdown has been requested via console signal or [`request_stop`].
#[must_use]
pub fn is_stop_requested() -> bool {
    STOP_REQUESTED.load(Ordering::Acquire)
}

/// Signals the runtime loop and OpenVR startup retry loop to exit cleanly.
pub fn request_stop() {
    STOP_REQUESTED.store(true, Ordering::Release);
}

/// Resets the global stop flag back to `false`.
pub fn reset_stop_flag() {
    STOP_REQUESTED.store(false, Ordering::Release);
}

/// RAII guard that removes the Win32 console control handler when dropped.
#[must_use = "dropping the guard immediately unregisters the console control handler"]
#[derive(Debug)]
pub struct CtrlHandlerGuard {
    _private: (),
}

impl Drop for CtrlHandlerGuard {
    fn drop(&mut self) {
        // SAFETY: `console_ctrl_handler` was registered by `install_ctrl_handler`.
        let _ = unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), false) };
    }
}

/// Installs the Win32 console control handler (`Ctrl+C`, `Ctrl+Break`, close, logoff, shutdown).
pub fn install_ctrl_handler() -> PlatformResult<CtrlHandlerGuard> {
    // SAFETY: `console_ctrl_handler` conforms to `PHANDLER_ROUTINE` and only sets an atomic flag.
    unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), true) }
        .map(|()| CtrlHandlerGuard { _private: () })
        .map_err(|err| PlatformError::win32("SetConsoleCtrlHandler", err))
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    match ctrl_type {
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT
        | CTRL_SHUTDOWN_EVENT => {
            request_stop();
            BOOL(1)
        }
        _ => BOOL(0),
    }
}
