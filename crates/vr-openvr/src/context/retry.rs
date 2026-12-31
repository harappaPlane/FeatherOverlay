use std::time::{Duration, Instant};

use crate::openvr_capi::{
    VR_INIT_ERROR_INIT_HMD_NOT_FOUND, VR_INIT_ERROR_INIT_HMD_NOT_FOUND_PRESENCE_FAILED,
    VR_INIT_ERROR_INIT_NO_SERVER_FOR_BACKGROUND_APP, VR_INIT_ERROR_INIT_NOT_INITIALIZED,
    VR_INIT_ERROR_INIT_REBOOTING_BUSY, VR_INIT_ERROR_IPC_COMPOSITOR_CONNECT_FAILED,
    VR_INIT_ERROR_IPC_COMPOSITOR_INIT_FAILED, VR_INIT_ERROR_IPC_CONNECT_FAILED,
    VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS,
    VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_TARGET_EXITED, VR_INIT_ERROR_IPC_FAILED,
    VR_INIT_ERROR_IPC_SHARED_STATE_INIT_FAILED,
};

/// Default retry delay when SteamVR is not yet running (`2000ms` per design doc 7.3).
pub const DEFAULT_RETRY_INTERVAL: Duration = Duration::from_millis(2000);

/// Polling granularity during retry sleep so `Ctrl+C` / stop signals wake promptly.
pub const RETRY_SLEEP_STEP: Duration = Duration::from_millis(50);

/// Classifies an OpenVR `EVRInitError` code as retryable (e.g. SteamVR not yet launched).
#[must_use]
pub const fn is_retryable_init_error(code: i32) -> bool {
    matches!(
        code,
        VR_INIT_ERROR_INIT_HMD_NOT_FOUND
            | VR_INIT_ERROR_INIT_NOT_INITIALIZED
            | VR_INIT_ERROR_INIT_NO_SERVER_FOR_BACKGROUND_APP
            | VR_INIT_ERROR_INIT_HMD_NOT_FOUND_PRESENCE_FAILED
            | VR_INIT_ERROR_INIT_REBOOTING_BUSY
            | VR_INIT_ERROR_IPC_CONNECT_FAILED
            | VR_INIT_ERROR_IPC_SHARED_STATE_INIT_FAILED
            | VR_INIT_ERROR_IPC_COMPOSITOR_INIT_FAILED
            | VR_INIT_ERROR_IPC_FAILED
            | VR_INIT_ERROR_IPC_COMPOSITOR_CONNECT_FAILED
            | VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS
            | VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_TARGET_EXITED
    )
}

/// Sleeps for up to `total` in `RETRY_SLEEP_STEP` increments, checking `should_stop`
/// before each slice. Returns `true` if the full duration elapsed, or `false` if interrupted.
pub fn sleep_interruptible<F>(total: Duration, should_stop: &mut F) -> bool
where
    F: FnMut() -> bool,
{
    let start = Instant::now();
    loop {
        if should_stop() {
            return false;
        }
        let elapsed = start.elapsed();
        if elapsed >= total {
            return true;
        }
        let remaining = total.saturating_sub(elapsed);
        std::thread::sleep(remaining.min(RETRY_SLEEP_STEP));
    }
}
