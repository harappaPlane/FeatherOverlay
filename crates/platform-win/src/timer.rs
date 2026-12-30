use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_FAILED};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
    TIMER_ALL_ACCESS, WaitForSingleObject,
};

use crate::error::{PlatformError, PlatformResult};

/// Converts a [`Duration`] into a relative Win32 waitable-timer due time in
/// 100-nanosecond intervals (negative value means relative to now).
///
/// Non-zero sub-100ns durations are rounded up to `-1` (100ns) so callers never
/// accidentally pass `0` for a non-zero sleep.
#[must_use]
pub fn duration_to_due_time_100ns(duration: Duration) -> i64 {
    if duration.is_zero() {
        return 0;
    }
    let nanos = duration.as_nanos();
    let ticks_u128 = (nanos / 100).max(1);
    let clamped = ticks_u128.min(i64::MAX as u128) as i64;
    -clamped
}

/// Creates a waitable timer handle, preferring `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`
/// and falling back to a standard waitable timer on pre-Win10 1803 systems.
pub fn create_timer_with_fallback<H, E, F>(mut create_fn: F) -> Result<H, E>
where
    F: FnMut(u32) -> Result<H, E>,
{
    create_fn(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION).or_else(|_| create_fn(0))
}

/// High-resolution waitable timer backed by `CreateWaitableTimerExW` with
/// `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`.
pub struct HighResTimer {
    handle: HANDLE,
}

// SAFETY: A Win32 waitable timer handle can be waited on or closed from any thread.
unsafe impl Send for HighResTimer {}

impl HighResTimer {
    /// Creates a new high-resolution waitable timer, falling back to a standard
    /// waitable timer when high-resolution timers are unavailable.
    pub fn new() -> PlatformResult<Self> {
        let handle = create_timer_with_fallback(|flags| {
            // SAFETY: Passing `None` for security attributes and timer name creates an
            // anonymous, process-private waitable timer handle.
            unsafe { CreateWaitableTimerExW(None, None, flags, TIMER_ALL_ACCESS.0) }
        })
        .map_err(|err| PlatformError::win32("CreateWaitableTimerExW", err))?;

        Ok(Self { handle })
    }

    /// Sleeps for approximately `duration` using the high-resolution waitable timer.
    pub fn sleep(&self, duration: Duration) -> PlatformResult<()> {
        if duration.is_zero() {
            return Ok(());
        }

        let due_time = duration_to_due_time_100ns(duration);
        // SAFETY: `self.handle` is a valid timer handle owned by `self`, and
        // `due_time` points to a valid `i64` for the duration of the call.
        unsafe {
            SetWaitableTimer(self.handle, &due_time, 0, None, None, false)
                .map_err(|err| PlatformError::win32("SetWaitableTimer", err))?;

            let wait_res = WaitForSingleObject(self.handle, INFINITE);
            if wait_res == WAIT_FAILED {
                return Err(PlatformError::win32(
                    "WaitForSingleObject",
                    windows::core::Error::from_win32(),
                ));
            }
        }
        Ok(())
    }
}

impl Drop for HighResTimer {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            // SAFETY: `self.handle` is uniquely owned by `self` and closed once on drop.
            if let Err(err) = unsafe { CloseHandle(self.handle) } {
                log::warn!("[timer] CloseHandle failed: {err}");
            }
        }
    }
}
