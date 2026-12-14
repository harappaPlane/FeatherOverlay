use std::ffi::CString;
use std::path::Path;
use std::time::Duration;

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{
    FNTABLE_IVRAPPLICATIONS_VERSION, FNTABLE_IVRINPUT_VERSION, FNTABLE_IVROVERLAY_VERSION,
    FNTABLE_IVRSYSTEM_VERSION, OpenVrLibrary, VR_APPLICATION_ERROR_NONE, VR_APPLICATION_OVERLAY,
    VR_EVENT_PROCESS_QUIT, VR_EVENT_QUIT, VR_INIT_ERROR_INIT_HMD_NOT_FOUND,
    VR_INIT_ERROR_INIT_HMD_NOT_FOUND_PRESENCE_FAILED,
    VR_INIT_ERROR_INIT_NO_SERVER_FOR_BACKGROUND_APP, VR_INIT_ERROR_INIT_NOT_INITIALIZED,
    VR_INIT_ERROR_IPC_CONNECT_FAILED, VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS,
    VR_IVRApplications_FnTable, VR_IVRInput_FnTable, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
    VREvent_t,
};

/// Default retry delay when SteamVR is not yet running (`2000ms` per design doc 7.3).
pub const DEFAULT_RETRY_INTERVAL: Duration = Duration::from_millis(2000);

/// High-level result returned by [`VrContext::poll_events`].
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

/// Owns the initialized OpenVR runtime session and flat C-API function tables.
///
/// Automatically invokes `VR_ShutdownInternal` on [`Drop`].
pub struct VrContext {
    lib: OpenVrLibrary,
    system: *const VR_IVRSystem_FnTable,
    overlay: *const VR_IVROverlay_FnTable,
    input: *const VR_IVRInput_FnTable,
    applications: *const VR_IVRApplications_FnTable,
    initialized: bool,
}

impl VrContext {
    /// Loads `openvr_api.dll` and initializes OpenVR in `VRApplication_Overlay` mode.
    pub fn init() -> VrResult<Self> {
        let lib = OpenVrLibrary::load()?;
        Self::init_with_library(lib)
    }

    /// Loads OpenVR from an explicit DLL path and initializes `VRApplication_Overlay` mode.
    pub fn init_from_dll(path: &Path) -> VrResult<Self> {
        let lib = OpenVrLibrary::load_from(path)?;
        Self::init_with_library(lib)
    }

    /// Retries [`Self::init`] on retryable init errors until success, cancellation, or limit.
    pub fn init_with_retry<F>(
        retry_interval: Duration,
        max_attempts: Option<u32>,
        mut should_stop: F,
    ) -> VrResult<Self>
    where
        F: FnMut() -> bool,
    {
        let mut attempts: u32 = 0;
        loop {
            if should_stop() {
                return Err(VrError::InitCancelled);
            }
            attempts = attempts.saturating_add(1);
            match Self::init() {
                Ok(ctx) => return Ok(ctx),
                Err(err) if err.is_retryable() => {
                    if let Some(limit) = max_attempts
                        && attempts >= limit
                    {
                        return Err(err);
                    }
                    std::thread::sleep(retry_interval);
                }
                Err(err) => return Err(err),
            }
        }
    }

    fn init_with_library(lib: OpenVrLibrary) -> VrResult<Self> {
        // SAFETY: Paired with `shutdown_internal` on failure or in `Drop`.
        unsafe { lib.init_internal2(VR_APPLICATION_OVERLAY) }.map_err(|code| {
            VrError::InitFailed {
                code,
                retryable: is_retryable_init_error(code),
            }
        })?;

        let tables = Self::resolve_tables(&lib);
        let (system, overlay, input, applications) = match tables {
            Ok(t) => t,
            Err(err) => {
                // SAFETY: `init_internal2` succeeded above; shut down before returning.
                unsafe { lib.shutdown_internal() };
                return Err(err);
            }
        };

        Ok(Self {
            lib,
            system,
            overlay,
            input,
            applications,
            initialized: true,
        })
    }

    fn resolve_tables(
        lib: &OpenVrLibrary,
    ) -> VrResult<(
        *const VR_IVRSystem_FnTable,
        *const VR_IVROverlay_FnTable,
        *const VR_IVRInput_FnTable,
        *const VR_IVRApplications_FnTable,
    )> {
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

    /// Polls all queued OpenVR events. On `VREvent_Quit`, acknowledges exit and returns `Quit`.
    #[must_use]
    pub fn poll_events(&self) -> VrEventAction {
        let mut event = VREvent_t::default();
        let event_size = std::mem::size_of::<VREvent_t>() as u32;
        // SAFETY: `self.system` is valid for the lifetime of `self`.
        let sys = unsafe { &*self.system };
        let Some(poll_fn) = sys.PollNextEvent else {
            return VrEventAction::Continue;
        };

        let mut should_quit = false;
        // SAFETY: `event` is valid and `event_size` matches `sizeof(VREvent_t)`.
        while unsafe { poll_fn(&mut event, event_size) } {
            if event.eventType == VR_EVENT_QUIT || event.eventType == VR_EVENT_PROCESS_QUIT {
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

    /// Registers a `.vrmanifest` file with SteamVR via `IVRApplications::AddApplicationManifest`.
    pub fn register_manifest(&self, manifest_path: &Path, temporary: bool) -> VrResult<()> {
        let c_path = path_to_cstring(manifest_path)?;
        // SAFETY: `self.applications` is valid for the lifetime of `self`.
        let apps = unsafe { &*self.applications };
        let add_fn = apps
            .AddApplicationManifest
            .ok_or(VrError::InterfaceUnavailable {
                name: "IVRApplications::AddApplicationManifest",
                code: -1,
            })?;
        // SAFETY: `c_path` is a valid NUL-terminated string.
        let err = unsafe { add_fn(c_path.as_ptr(), temporary) };
        if err != VR_APPLICATION_ERROR_NONE {
            return Err(VrError::ApplicationError {
                op: "AddApplicationManifest",
                code: err,
            });
        }
        Ok(())
    }

    pub(crate) fn system_fn(&self) -> *const VR_IVRSystem_FnTable {
        self.system
    }

    pub(crate) fn overlay_fn(&self) -> *const VR_IVROverlay_FnTable {
        self.overlay
    }

    pub(crate) fn input_fn(&self) -> *const VR_IVRInput_FnTable {
        self.input
    }
}

impl Drop for VrContext {
    fn drop(&mut self) {
        if self.initialized {
            self.initialized = false;
            // SAFETY: `VR_InitInternal2` succeeded and `Drop` runs at most once.
            unsafe { self.lib.shutdown_internal() };
        }
    }
}
