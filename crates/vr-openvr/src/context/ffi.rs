use std::ffi::CString;
use std::path::Path;

use crate::error::{VrError, VrResult};
use crate::openvr_capi::{
    FNTABLE_IVRAPPLICATIONS_VERSION, FNTABLE_IVRINPUT_VERSION, FNTABLE_IVROVERLAY_VERSION,
    FNTABLE_IVRSYSTEM_VERSION, OpenVrLibrary, VR_APPLICATION_ERROR_NONE,
    VR_IVRApplications_FnTable, VR_IVRInput_FnTable, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
};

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
