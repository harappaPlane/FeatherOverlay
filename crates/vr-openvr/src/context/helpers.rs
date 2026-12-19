use std::ffi::CString;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{
    FNTABLE_IVRAPPLICATIONS_VERSION, FNTABLE_IVRINPUT_VERSION, FNTABLE_IVROVERLAY_VERSION,
    FNTABLE_IVRSYSTEM_VERSION, OpenVrLibrary, VR_APPLICATION_ERROR_NONE, VR_EVENT_QUIT,
    VR_INIT_ERROR_INIT_HMD_NOT_FOUND, VR_INIT_ERROR_INIT_HMD_NOT_FOUND_PRESENCE_FAILED,
    VR_INIT_ERROR_INIT_NO_SERVER_FOR_BACKGROUND_APP, VR_INIT_ERROR_INIT_NOT_INITIALIZED,
    VR_INIT_ERROR_INIT_REBOOTING_BUSY, VR_INIT_ERROR_IPC_COMPOSITOR_CONNECT_FAILED,
    VR_INIT_ERROR_IPC_COMPOSITOR_INIT_FAILED, VR_INIT_ERROR_IPC_CONNECT_FAILED,
    VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS,
    VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_TARGET_EXITED, VR_INIT_ERROR_IPC_FAILED,
    VR_INIT_ERROR_IPC_SHARED_STATE_INIT_FAILED, VR_IVRApplications_FnTable, VR_IVRInput_FnTable,
    VR_IVROverlay_FnTable, VR_IVRSystem_FnTable, VREvent_t,
};

/// Default retry delay when SteamVR is not yet running (`2000ms` per design doc 7.3).
pub const DEFAULT_RETRY_INTERVAL: Duration = Duration::from_millis(2000);

/// Polling granularity during retry sleep so `Ctrl+C` / stop signals wake promptly.
pub const RETRY_SLEEP_STEP: Duration = Duration::from_millis(50);

/// High-level result returned by [`crate::context::VrContext::poll_events`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VrEventAction {
    /// Continue normal main-loop execution.
    Continue,
    /// SteamVR requested process exit (`VREvent_Quit`).
    Quit,
}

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

/// Polls all queued OpenVR events from `sys`. Only `VREvent_Quit (700)` triggers
/// `AcknowledgeQuit_Exiting` and returns [`VrEventAction::Quit`]; other process
/// broadcasts such as `VREvent_ProcessQuit (701)` are ignored.
#[must_use]
pub fn poll_events_from_table(sys: &VR_IVRSystem_FnTable) -> VrEventAction {
    let mut event = VREvent_t::default();
    let event_size = std::mem::size_of::<VREvent_t>() as u32;
    let Some(poll_fn) = sys.PollNextEvent else {
        return VrEventAction::Continue;
    };

    let mut should_quit = false;
    // SAFETY: `event` is valid and `event_size` matches `sizeof(VREvent_t)`.
    while unsafe { poll_fn(&mut event, event_size) } {
        if event.eventType == VR_EVENT_QUIT {
            should_quit = true;
        }
    }

    if should_quit {
        if let Some(ack_fn) = sys.AcknowledgeQuit_Exiting {
            // SAFETY: Valid function pointer from initialized `IVRSystem`.
            unsafe { ack_fn() };
        }
        return VrEventAction::Quit;
    }
    VrEventAction::Continue
}

/// Reads the DXGI adapter index reported by OpenVR's `IVRSystem::GetDXGIOutputInfo`.
/// Returns `None` if the function pointer is absent or reports a negative index.
#[must_use]
pub fn dxgi_adapter_index_from_table(sys: &VR_IVRSystem_FnTable) -> Option<u32> {
    let get_adapter = sys.GetDXGIOutputInfo?;
    let mut idx: i32 = -1;
    // SAFETY: `get_adapter` is a valid function pointer from initialized `IVRSystem`.
    unsafe { get_adapter(&mut idx) };
    u32::try_from(idx).ok()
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

/// Enables or disables SteamVR auto-launch for `app_key` via `IVRApplications`.
pub fn set_application_auto_launch_from_table(
    apps: &VR_IVRApplications_FnTable,
    app_key: &str,
    auto_launch: bool,
) -> VrResult<()> {
    if app_key.is_empty() {
        return Err(VrError::InvalidArgument("app_key must not be empty"));
    }
    let c_key = CString::new(app_key)
        .map_err(|_| VrError::InvalidArgument("app_key must not contain interior NUL"))?;
    let set_fn = apps
        .SetApplicationAutoLaunch
        .ok_or(VrError::InterfaceUnavailable {
            name: "IVRApplications::SetApplicationAutoLaunch",
            code: -1,
        })?;
    // SAFETY: `c_key` is a valid NUL-terminated string for the duration of the call.
    let err = unsafe { set_fn(c_key.as_ptr(), auto_launch) };
    if err != VR_APPLICATION_ERROR_NONE {
        return Err(VrError::ApplicationError {
            op: "SetApplicationAutoLaunch",
            code: err,
        });
    }
    Ok(())
}

/// Converts a filesystem path into a NUL-terminated [`CString`] for OpenVR C-API calls.
pub fn path_to_cstring(path: &Path) -> VrResult<CString> {
    let s = path
        .to_str()
        .ok_or_else(|| VrError::InvalidPath(path.display().to_string()))?;
    CString::new(s).map_err(|_| VrError::InvalidPath(path.display().to_string()))
}

pub(crate) type ResolvedFnTables = (
    *const VR_IVRSystem_FnTable,
    *const VR_IVROverlay_FnTable,
    *const VR_IVRInput_FnTable,
    *const VR_IVRApplications_FnTable,
);

pub(crate) fn resolve_fn_tables(lib: &OpenVrLibrary) -> VrResult<ResolvedFnTables> {
    // SAFETY: OpenVR is initialized; each FnTable struct matches its C-API version.
    unsafe {
        let system = lib.get_generic_interface::<VR_IVRSystem_FnTable>(
            FNTABLE_IVRSYSTEM_VERSION,
            "IVRSystem_022",
        )?;
        let overlay = lib.get_generic_interface::<VR_IVROverlay_FnTable>(
            FNTABLE_IVROVERLAY_VERSION,
            "IVROverlay_027",
        )?;
        let input = lib.get_generic_interface::<VR_IVRInput_FnTable>(
            FNTABLE_IVRINPUT_VERSION,
            "IVRInput_010",
        )?;
        let applications = lib.get_generic_interface::<VR_IVRApplications_FnTable>(
            FNTABLE_IVRAPPLICATIONS_VERSION,
            "IVRApplications_007",
        )?;
        Ok((system, overlay, input, applications))
    }
}
