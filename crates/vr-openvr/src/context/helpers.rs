use std::ffi::CString;
use std::path::Path;
use std::time::Duration;

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{
    FNTABLE_IVRAPPLICATIONS_VERSION, FNTABLE_IVRINPUT_VERSION, FNTABLE_IVROVERLAY_VERSION,
    FNTABLE_IVRSYSTEM_VERSION, OpenVrLibrary, VR_INIT_ERROR_INIT_HMD_NOT_FOUND,
    VR_INIT_ERROR_INIT_HMD_NOT_FOUND_PRESENCE_FAILED,
    VR_INIT_ERROR_INIT_NO_SERVER_FOR_BACKGROUND_APP, VR_INIT_ERROR_INIT_NOT_INITIALIZED,
    VR_INIT_ERROR_IPC_CONNECT_FAILED, VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS,
    VR_IVRApplications_FnTable, VR_IVRInput_FnTable, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
};

/// Default retry delay when SteamVR is not yet running (`2000ms` per design doc 7.3).
pub const DEFAULT_RETRY_INTERVAL: Duration = Duration::from_millis(2000);

/// High-level result returned by [`crate::context::VrContext::poll_events`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VrEventAction {
    /// Continue normal main-loop execution.
    Continue,
    /// SteamVR requested process exit (`VREvent_Quit` / `VREvent_ProcessQuit`).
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
            | VR_INIT_ERROR_IPC_CONNECT_FAILED
            | VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS
    )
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
