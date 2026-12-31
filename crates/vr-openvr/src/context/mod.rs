mod events;
mod ffi;
mod retry;

use std::path::Path;
use std::time::Duration;

pub use events::{VrEventAction, poll_events_from_table};
pub use ffi::{
    dxgi_adapter_index_from_table, path_to_cstring, set_application_auto_launch_from_table,
};
pub use retry::{
    DEFAULT_RETRY_INTERVAL, RETRY_SLEEP_STEP, is_retryable_init_error, sleep_interruptible,
};

use crate::context::ffi::{ResolvedFnTables, resolve_fn_tables};
use crate::error::{VrError, VrResult};
use crate::openvr_capi::{
    OpenVrLibrary, VR_APPLICATION_ERROR_NONE, VR_APPLICATION_OVERLAY, VR_IVRApplications_FnTable,
    VR_IVRInput_FnTable, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
};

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

    /// Retries OpenVR initialization on retryable init errors until success, cancellation, or limit.
    ///
    /// Loads `openvr_api.dll` once outside the retry loop and polls `should_stop` in
    /// 50ms increments while waiting between attempts.
    pub fn init_with_retry<F>(
        retry_interval: Duration,
        max_attempts: Option<u32>,
        mut should_stop: F,
    ) -> VrResult<Self>
    where
        F: FnMut() -> bool,
    {
        if should_stop() {
            return Err(VrError::InitCancelled);
        }
        let lib = OpenVrLibrary::load()?;
        let mut attempts: u32 = 0;
        loop {
            if should_stop() {
                return Err(VrError::InitCancelled);
            }
            attempts = attempts.saturating_add(1);
            match Self::init_session(&lib) {
                Ok((system, overlay, input, applications)) => {
                    return Ok(Self {
                        lib,
                        system,
                        overlay,
                        input,
                        applications,
                        initialized: true,
                    });
                }
                Err(err) if err.is_retryable() => {
                    if let Some(limit) = max_attempts
                        && attempts >= limit
                    {
                        return Err(err);
                    }
                    if !sleep_interruptible(retry_interval, &mut should_stop) {
                        return Err(VrError::InitCancelled);
                    }
                }
                Err(err) => return Err(err),
            }
        }
    }

    fn init_with_library(lib: OpenVrLibrary) -> VrResult<Self> {
        let (system, overlay, input, applications) = Self::init_session(&lib)?;
        Ok(Self {
            lib,
            system,
            overlay,
            input,
            applications,
            initialized: true,
        })
    }

    fn init_session(lib: &OpenVrLibrary) -> VrResult<ResolvedFnTables> {
        // SAFETY: Paired with `shutdown_internal` on failure or in `Drop`.
        unsafe { lib.init_internal2(VR_APPLICATION_OVERLAY) }.map_err(|code| {
            VrError::InitFailed {
                code,
                retryable: is_retryable_init_error(code),
            }
        })?;

        match resolve_fn_tables(lib) {
            Ok(tables) => Ok(tables),
            Err(err) => {
                // SAFETY: `init_internal2` succeeded above; shut down before returning.
                unsafe { lib.shutdown_internal() };
                Err(err)
            }
        }
    }

    /// Polls all queued OpenVR events. On `VREvent_Quit`, acknowledges exit and returns `Quit`.
    #[must_use]
    pub fn poll_events(&self) -> VrEventAction {
        // SAFETY: `self.system` is valid for the lifetime of `self`.
        let sys = unsafe { &*self.system };
        poll_events_from_table(sys)
    }

    /// Returns the DXGI adapter index reported by OpenVR (`IVRSystem::GetDXGIOutputInfo`).
    #[must_use]
    pub fn dxgi_adapter_index(&self) -> Option<u32> {
        // SAFETY: `self.system` is valid for the lifetime of `self`.
        let sys = unsafe { &*self.system };
        dxgi_adapter_index_from_table(sys)
    }

    /// Registers a `.vrmanifest` file with SteamVR via `IVRApplications::AddApplicationManifest`.
    pub fn register_manifest(&self, manifest_path: &Path, temporary: bool) -> VrResult<()> {
        crate::input::validate_manifest_path(manifest_path)?;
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

    /// Enables or disables SteamVR auto-launch for `app_key` via `IVRApplications`.
    pub fn set_application_auto_launch(&self, app_key: &str, auto_launch: bool) -> VrResult<()> {
        // SAFETY: `self.applications` is valid for the lifetime of `self`.
        let apps = unsafe { &*self.applications };
        set_application_auto_launch_from_table(apps, app_key, auto_launch)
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
