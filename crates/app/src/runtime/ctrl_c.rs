use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use platform_win::{PlatformError, PlatformResult};
use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_COMPLETE: AtomicBool = AtomicBool::new(false);

const CLOSE_WAIT_TIMEOUT: Duration = Duration::from_millis(3500);
const CLOSE_WAIT_STEP: Duration = Duration::from_millis(10);

/// Returns `true` when graceful shutdown has been requested via console signal or [`request_stop`].
#[must_use]
pub fn is_stop_requested() -> bool {
    STOP_REQUESTED.load(Ordering::Acquire)
}

/// Signals the runtime loop and OpenVR startup retry loop to exit cleanly.
pub fn request_stop() {
    STOP_REQUESTED.store(true, Ordering::Release);
}

/// Resets both the global stop flag and shutdown-complete flag back to `false`.
pub fn reset_stop_flag() {
    STOP_REQUESTED.store(false, Ordering::Release);
    SHUTDOWN_COMPLETE.store(false, Ordering::Release);
}

/// Marks the main runtime shutdown sequence as complete so a waiting console close handler
/// can return safely without terminating cleanup prematurely.
pub fn mark_shutdown_complete() {
    SHUTDOWN_COMPLETE.store(true, Ordering::Release);
}

/// Returns `true` if [`mark_shutdown_complete`] has been signaled since the last reset.
#[must_use]
pub fn is_shutdown_complete() -> bool {
    SHUTDOWN_COMPLETE.load(Ordering::Acquire)
}

/// Waits up to `timeout` for [`mark_shutdown_complete`] to be signaled.
/// Returns `true` if shutdown completed within `timeout`, or `false` on timeout.
#[must_use]
pub fn wait_for_shutdown_complete(timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if is_shutdown_complete() {
            return true;
        }
        let elapsed = start.elapsed();
        if elapsed >= timeout {
            return false;
        }
        let remaining = timeout.saturating_sub(elapsed);
        std::thread::sleep(remaining.min(CLOSE_WAIT_STEP));
    }
}

/// RAII guard that signals [`mark_shutdown_complete`] on drop (normal exit or unwind).
pub struct ShutdownCompleteGuard;

impl Drop for ShutdownCompleteGuard {
    fn drop(&mut self) {
        mark_shutdown_complete();
    }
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
        if let Err(err) = unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), false) } {
            log::warn!("[ctrl] failed to unregister console ctrl handler: {err}");
        }
    }
}

/// Installs the Win32 console control handler (`Ctrl+C`, `Ctrl+Break`, close, logoff, shutdown).
pub fn install_ctrl_handler() -> PlatformResult<CtrlHandlerGuard> {
    // SAFETY: `console_ctrl_handler` conforms to `PHANDLER_ROUTINE`.
    unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), true) }
        .map(|()| CtrlHandlerGuard { _private: () })
        .map_err(|err| PlatformError::win32("SetConsoleCtrlHandler", err))
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    match ctrl_type {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => {
            request_stop();
            BOOL(1)
        }
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => {
            request_stop();
            if !wait_for_shutdown_complete(CLOSE_WAIT_TIMEOUT) {
                crate::logging::write_nonblocking_line(
                    "WARN",
                    "[ctrl] shutdown did not complete within close wait timeout",
                );
            }
            BOOL(1)
        }
        _ => BOOL(0),
    }
}
