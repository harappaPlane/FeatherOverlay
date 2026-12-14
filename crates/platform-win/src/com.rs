use std::marker::PhantomData;

use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use crate::error::{PlatformError, PlatformResult};

/// RAII guard for a successful `RoInitialize(RO_INIT_MULTITHREADED)` call.
///
/// Calls `RoUninitialize()` exactly once on [`Drop`]. The guard is `!Send` and
/// `!Sync` so it can only be dropped on the thread that initialized COM/WinRT.
#[must_use = "dropping the guard immediately uninitializes COM/WinRT on this thread"]
#[derive(Debug)]
pub struct ComMtaGuard {
    _not_send_sync: PhantomData<*const ()>,
}

impl Drop for ComMtaGuard {
    fn drop(&mut self) {
        // SAFETY: this guard is only constructed after a successful `RoInitialize`
        // on the current thread (`!Send` guarantees same-thread drop).
        unsafe { RoUninitialize() };
    }
}

/// Initializes COM/WinRT in the multithreaded apartment (MTA) for the calling thread.
///
/// Both `S_OK` and `S_FALSE` (already initialized as MTA) increment the
/// per-thread reference count, so each returns a guard that balances it with
/// `RoUninitialize()`. Failures such as `RPC_E_CHANGED_MODE` (thread already in
/// an STA) return [`PlatformError::Win32Error`] without calling `RoUninitialize`.
pub fn init_com_mta() -> PlatformResult<ComMtaGuard> {
    // SAFETY: `RoInitialize` has no pointer arguments; failure is reported via HRESULT.
    match unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
        Ok(()) => Ok(ComMtaGuard {
            _not_send_sync: PhantomData,
        }),
        Err(err) => Err(PlatformError::win32("RoInitialize", err)),
    }
}
