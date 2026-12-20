#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::{CStr, c_char, c_void};
use std::path::Path;

use libloading::Library;

use crate::error::{VrError, VrResult};

/// Default OpenVR runtime DLL filename on Windows.
pub const OPENVR_DLL_NAME: &str = "openvr_api.dll";

/// SteamVR application key for this overlay (matches `assets/manifest.vrmanifest`).
pub const VR_OVERLAY_APP_KEY: &str = "vr_overlay.desktop_overlay";

/// OpenVR C-API flat function table interface versions.
pub const FNTABLE_IVRSYSTEM_VERSION: &CStr = c"FnTable:IVRSystem_022";
pub const FNTABLE_IVROVERLAY_VERSION: &CStr = c"FnTable:IVROverlay_027";
pub const FNTABLE_IVRINPUT_VERSION: &CStr = c"FnTable:IVRInput_010";
pub const FNTABLE_IVRAPPLICATIONS_VERSION: &CStr = c"FnTable:IVRApplications_007";

pub type VROverlayHandle_t = u64;
pub type VRActionHandle_t = u64;
pub type VRActionSetHandle_t = u64;
pub type VRInputValueHandle_t = u64;
pub type TrackedDeviceIndex_t = u32;
pub type PropertyContainerHandle_t = u64;

pub const INVALID_OVERLAY_HANDLE: VROverlayHandle_t = 0;
pub const INVALID_ACTION_HANDLE: VRActionHandle_t = 0;
pub const INVALID_ACTION_SET_HANDLE: VRActionSetHandle_t = 0;
pub const INVALID_INPUT_VALUE_HANDLE: VRInputValueHandle_t = 0;

pub const K_UN_TRACKED_DEVICE_INDEX_HMD: TrackedDeviceIndex_t = 0;
pub const K_UN_MAX_TRACKED_DEVICE_COUNT: usize = 64;
pub const K_UN_TRACKED_DEVICE_INDEX_INVALID: TrackedDeviceIndex_t = 0xFFFF_FFFF;

// EVRApplicationType
pub const VR_APPLICATION_OVERLAY: i32 = 2;

// ETrackingUniverseOrigin
pub const TRACKING_UNIVERSE_STANDING: i32 = 1;

// ETextureType / EColorSpace
pub const TEXTURE_TYPE_DIRECTX: i32 = 0;
pub const COLOR_SPACE_AUTO: i32 = 0;

// EVREventType
pub const VR_EVENT_QUIT: u32 = 700;
pub const VR_EVENT_PROCESS_QUIT: u32 = 701;

// ETrackedDeviceClass
pub const TRACKED_DEVICE_CLASS_INVALID: i32 = 0;
pub const TRACKED_DEVICE_CLASS_HMD: i32 = 1;
pub const TRACKED_DEVICE_CLASS_CONTROLLER: i32 = 2;
pub const TRACKED_DEVICE_CLASS_GENERIC_TRACKER: i32 = 3;

// ETrackedControllerRole
pub const TRACKED_CONTROLLER_ROLE_INVALID: i32 = 0;
pub const TRACKED_CONTROLLER_ROLE_LEFT_HAND: i32 = 1;
pub const TRACKED_CONTROLLER_ROLE_RIGHT_HAND: i32 = 2;

// ETrackedDeviceProperty (battery, OpenVR v2.5.1 openvr_capi.h)
pub const PROP_DEVICE_IS_CHARGING_BOOL: i32 = 1011;
pub const PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT: i32 = 1012;
pub const PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL: i32 = 1026;

// VROverlayFlags (OpenVR v2.5.1 openvr_capi.h)
pub const VR_OVERLAY_FLAG_IS_PREMULTIPLIED: u32 = 1 << 21;

// Success codes
pub const VR_INIT_ERROR_NONE: i32 = 0;
pub const VR_OVERLAY_ERROR_NONE: i32 = 0;
pub const VR_INPUT_ERROR_NONE: i32 = 0;
pub const VR_APPLICATION_ERROR_NONE: i32 = 0;
pub const TRACKED_PROP_SUCCESS: i32 = 0;

// Common retryable EVRInitError codes (SteamVR not running / HMD not ready / IPC)
pub const VR_INIT_ERROR_INIT_HMD_NOT_FOUND: i32 = 108;
pub const VR_INIT_ERROR_INIT_NOT_INITIALIZED: i32 = 109;
pub const VR_INIT_ERROR_INIT_NO_SERVER_FOR_BACKGROUND_APP: i32 = 121;
pub const VR_INIT_ERROR_INIT_HMD_NOT_FOUND_PRESENCE_FAILED: i32 = 126;
pub const VR_INIT_ERROR_INIT_REBOOTING_BUSY: i32 = 137;
pub const VR_INIT_ERROR_IPC_CONNECT_FAILED: i32 = 301;
pub const VR_INIT_ERROR_IPC_SHARED_STATE_INIT_FAILED: i32 = 302;
pub const VR_INIT_ERROR_IPC_COMPOSITOR_INIT_FAILED: i32 = 303;
pub const VR_INIT_ERROR_IPC_FAILED: i32 = 305;
pub const VR_INIT_ERROR_IPC_COMPOSITOR_CONNECT_FAILED: i32 = 306;
pub const VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_MULTIPLE_ATTEMPTS: i32 = 308;
pub const VR_INIT_ERROR_IPC_CONNECT_FAILED_AFTER_TARGET_EXITED: i32 = 309;

/// Row-major 3x4 affine transformation matrix used by OpenVR.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HmdMatrix34_t {
    pub m: [[f32; 4]; 3],
}

/// 3-component vector used in OpenVR pose structs.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HmdVector3_t {
    pub v: [f32; 3],
}

/// Tracked device pose returned by OpenVR.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TrackedDevicePose_t {
    pub mDeviceToAbsoluteTracking: HmdMatrix34_t,
    pub vVelocity: HmdVector3_t,
    pub vAngularVelocity: HmdVector3_t,
    pub eTrackingResult: i32,
    pub bPoseIsValid: u8,
    pub bDeviceIsConnected: u8,
}

/// Graphics API texture descriptor passed to `IVROverlay::SetOverlayTexture`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Texture_t {
    pub handle: *mut c_void,
    pub eType: i32,
    pub eColorSpace: i32,
}

/// Normalized UV sub-rectangle passed to `IVROverlay::SetOverlayTextureBounds`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VRTextureBounds_t {
    pub uMin: f32,
    pub vMin: f32,
    pub uMax: f32,
    pub vMax: f32,
}

/// OpenVR event payload returned by `IVRSystem::PollNextEvent`.
///
/// On Windows x64, `VREvent_Data_t` is 48 bytes / 8-byte aligned (`VREvent_Reserved_t`
/// and `VREvent_ProgressUpdate_t`), placing `data` at offset 16 with total size 64.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct VREvent_t {
    pub eventType: u32,
    pub trackedDeviceIndex: TrackedDeviceIndex_t,
    pub eventAgeSeconds: f32,
    pub data: [u64; 6],
}

/// Active action set entry passed to `IVRInput::UpdateActionState`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VRActiveActionSet_t {
    pub ulActionSet: VRActionSetHandle_t,
    pub ulRestrictedToDevice: VRInputValueHandle_t,
    pub ulSecondaryActionSet: VRActionSetHandle_t,
    pub unPadding: u32,
    pub nPriority: i32,
}

/// Digital action state returned by `IVRInput::GetDigitalActionData`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputDigitalActionData_t {
    pub bActive: u8,
    pub activeOrigin: VRInputValueHandle_t,
    pub bState: u8,
    pub bChanged: u8,
    pub fUpdateTime: f32,
}

/// Analog action state returned by `IVRInput::GetAnalogActionData`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputAnalogActionData_t {
    pub bActive: u8,
    pub activeOrigin: VRInputValueHandle_t,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub deltaX: f32,
    pub deltaY: f32,
    pub deltaZ: f32,
    pub fUpdateTime: f32,
}

/// Pose action state returned by `IVRInput::GetPoseActionDataRelativeToNow` / `ForNextFrame`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputPoseActionData_t {
    pub bActive: u8,
    pub activeOrigin: VRInputValueHandle_t,
    pub pose: TrackedDevicePose_t,
}

type FnPtrPlaceholder = *const c_void;

/// Flat function table matching `openvr_capi.h` `VR_IVRSystem_FnTable` (`IVRSystem_022`).
#[repr(C)]
pub struct VR_IVRSystem_FnTable {
    pub _slot00_get_recommended_render_target_size: FnPtrPlaceholder,
    pub _slot01_get_projection_matrix: FnPtrPlaceholder,
    pub _slot02_get_projection_raw: FnPtrPlaceholder,
    pub _slot03_compute_distortion: FnPtrPlaceholder,
    pub _slot04_get_eye_to_head_transform: FnPtrPlaceholder,
    pub _slot05_get_time_since_last_vsync: FnPtrPlaceholder,
    pub _slot06_get_d3d9_adapter_index: FnPtrPlaceholder,
    pub GetDXGIOutputInfo: Option<unsafe extern "system" fn(pnAdapterIndex: *mut i32)>,
    pub _slot08_get_output_device: FnPtrPlaceholder,
    pub _slot09_is_display_on_desktop: FnPtrPlaceholder,
    pub _slot10_set_display_visibility: FnPtrPlaceholder,
    pub GetDeviceToAbsoluteTrackingPose: Option<
        unsafe extern "system" fn(
            eOrigin: i32,
            fPredictedSecondsToPhotonsFromNow: f32,
            pTrackedDevicePoseArray: *mut TrackedDevicePose_t,
            unTrackedDevicePoseArrayCount: u32,
        ),
    >,
    pub _slot12_get_seated_zero_pose: FnPtrPlaceholder,
    pub _slot13_get_raw_zero_pose: FnPtrPlaceholder,
    pub _slot14_get_sorted_tracked_device_indices: FnPtrPlaceholder,
    pub _slot15_get_tracked_device_activity_level: FnPtrPlaceholder,
    pub _slot16_apply_transform: FnPtrPlaceholder,
    pub GetTrackedDeviceIndexForControllerRole:
        Option<unsafe extern "system" fn(unDeviceType: i32) -> TrackedDeviceIndex_t>,
    pub GetControllerRoleForTrackedDeviceIndex:
        Option<unsafe extern "system" fn(unDeviceIndex: TrackedDeviceIndex_t) -> i32>,
    pub GetTrackedDeviceClass:
        Option<unsafe extern "system" fn(unDeviceIndex: TrackedDeviceIndex_t) -> i32>,
    pub IsTrackedDeviceConnected:
        Option<unsafe extern "system" fn(unDeviceIndex: TrackedDeviceIndex_t) -> bool>,
    pub GetBoolTrackedDeviceProperty: Option<
        unsafe extern "system" fn(
            unDeviceIndex: TrackedDeviceIndex_t,
            prop: i32,
            pError: *mut i32,
        ) -> bool,
    >,
    pub GetFloatTrackedDeviceProperty: Option<
        unsafe extern "system" fn(
            unDeviceIndex: TrackedDeviceIndex_t,
            prop: i32,
            pError: *mut i32,
        ) -> f32,
    >,
    pub _slot23_get_int32_prop: FnPtrPlaceholder,
    pub _slot24_get_uint64_prop: FnPtrPlaceholder,
    pub _slot25_get_matrix34_prop: FnPtrPlaceholder,
    pub _slot26_get_array_prop: FnPtrPlaceholder,
    pub _slot27_get_string_prop: FnPtrPlaceholder,
    pub _slot28_get_prop_error_name: FnPtrPlaceholder,
    pub PollNextEvent:
        Option<unsafe extern "system" fn(pEvent: *mut VREvent_t, uncbVREvent: u32) -> bool>,
    pub _slot30_poll_next_event_with_pose: FnPtrPlaceholder,
    pub _slot31_get_event_type_name: FnPtrPlaceholder,
    pub _slot32_get_hidden_area_mesh: FnPtrPlaceholder,
    pub _slot33_get_controller_state: FnPtrPlaceholder,
    pub _slot34_get_controller_state_with_pose: FnPtrPlaceholder,
    pub _slot35_trigger_haptic_pulse: FnPtrPlaceholder,
    pub _slot36_get_button_id_name: FnPtrPlaceholder,
    pub _slot37_get_controller_axis_type_name: FnPtrPlaceholder,
    pub _slot38_is_input_available: FnPtrPlaceholder,
    pub _slot39_is_steamvr_drawing_controllers: FnPtrPlaceholder,
    pub _slot40_should_application_pause: FnPtrPlaceholder,
    pub _slot41_should_application_reduce_rendering_work: FnPtrPlaceholder,
    pub _slot42_perform_firmware_update: FnPtrPlaceholder,
    pub AcknowledgeQuit_Exiting: Option<unsafe extern "system" fn()>,
    pub _slot44_get_app_container_file_paths: FnPtrPlaceholder,
    pub _slot45_get_runtime_version: FnPtrPlaceholder,
}

/// Flat function table matching `openvr_capi.h` `VR_IVROverlay_FnTable` (`IVROverlay_027`).
#[repr(C)]
pub struct VR_IVROverlay_FnTable {
    pub _slot00_find_overlay: FnPtrPlaceholder,
    pub CreateOverlay: Option<
        unsafe extern "system" fn(
            pchOverlayKey: *const c_char,
            pchOverlayName: *const c_char,
            pOverlayHandle: *mut VROverlayHandle_t,
        ) -> i32,
    >,
    pub DestroyOverlay:
        Option<unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t) -> i32>,
    pub _slot03_get_overlay_key: FnPtrPlaceholder,
    pub _slot04_get_overlay_name: FnPtrPlaceholder,
    pub _slot05_set_overlay_name: FnPtrPlaceholder,
    pub _slot06_get_overlay_image_data: FnPtrPlaceholder,
    pub _slot07_get_overlay_error_name: FnPtrPlaceholder,
    pub _slot08_set_overlay_rendering_pid: FnPtrPlaceholder,
    pub _slot09_get_overlay_rendering_pid: FnPtrPlaceholder,
    pub SetOverlayFlag: Option<
        unsafe extern "system" fn(
            ulOverlayHandle: VROverlayHandle_t,
            eOverlayFlag: u32,
            bEnabled: bool,
        ) -> i32,
    >,
    pub _slot11_get_overlay_flag: FnPtrPlaceholder,
    pub _slot12_get_overlay_flags: FnPtrPlaceholder,
    pub _slot13_set_overlay_color: FnPtrPlaceholder,
    pub _slot14_get_overlay_color: FnPtrPlaceholder,
    pub SetOverlayAlpha:
        Option<unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t, fAlpha: f32) -> i32>,
    pub _slot16_get_overlay_alpha: FnPtrPlaceholder,
    pub _slot17_set_overlay_texel_aspect: FnPtrPlaceholder,
    pub _slot18_get_overlay_texel_aspect: FnPtrPlaceholder,
    pub SetOverlaySortOrder: Option<
        unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t, unSortOrder: u32) -> i32,
    >,
    pub _slot20_get_overlay_sort_order: FnPtrPlaceholder,
    pub SetOverlayWidthInMeters: Option<
        unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t, fWidthInMeters: f32) -> i32,
    >,
    pub _slot22_get_overlay_width_in_meters: FnPtrPlaceholder,
    pub _slot23_reserved_curvature: FnPtrPlaceholder,
    pub _slot24_reserved_get_curvature: FnPtrPlaceholder,
    pub _slot25_set_overlay_pre_curve_pitch: FnPtrPlaceholder,
    pub _slot26_get_overlay_pre_curve_pitch: FnPtrPlaceholder,
    pub _slot27_set_overlay_texture_color_space: FnPtrPlaceholder,
    pub _slot28_get_overlay_texture_color_space: FnPtrPlaceholder,
    pub SetOverlayTextureBounds: Option<
        unsafe extern "system" fn(
            ulOverlayHandle: VROverlayHandle_t,
            pOverlayTextureBounds: *const VRTextureBounds_t,
        ) -> i32,
    >,
    pub _slot30_get_overlay_texture_bounds: FnPtrPlaceholder,
    pub _slot31_get_overlay_transform_type: FnPtrPlaceholder,
    pub SetOverlayTransformAbsolute: Option<
        unsafe extern "system" fn(
            ulOverlayHandle: VROverlayHandle_t,
            eTrackingOrigin: i32,
            pmatTrackingOriginToOverlayTransform: *const HmdMatrix34_t,
        ) -> i32,
    >,
    pub _slot33_get_overlay_transform_absolute: FnPtrPlaceholder,
    pub SetOverlayTransformTrackedDeviceRelative: Option<
        unsafe extern "system" fn(
            ulOverlayHandle: VROverlayHandle_t,
            unTrackedDevice: TrackedDeviceIndex_t,
            pmatTrackedDeviceToOverlayTransform: *const HmdMatrix34_t,
        ) -> i32,
    >,
    pub _slot35_get_overlay_transform_tracked_device_relative: FnPtrPlaceholder,
    pub _slot36_set_overlay_transform_tracked_device_component: FnPtrPlaceholder,
    pub _slot37_get_overlay_transform_tracked_device_component: FnPtrPlaceholder,
    pub _slot38_set_overlay_transform_cursor: FnPtrPlaceholder,
    pub _slot39_get_overlay_transform_cursor: FnPtrPlaceholder,
    pub _slot40_set_overlay_transform_projection: FnPtrPlaceholder,
    pub ShowOverlay: Option<unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t) -> i32>,
    pub HideOverlay: Option<unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t) -> i32>,
    pub _slot43_is_overlay_visible: FnPtrPlaceholder,
    pub _slot44_get_transform_for_overlay_coordinates: FnPtrPlaceholder,
    pub _slot45_wait_frame_sync: FnPtrPlaceholder,
    pub _slot46_poll_next_overlay_event: FnPtrPlaceholder,
    pub _slot47_get_overlay_input_method: FnPtrPlaceholder,
    pub _slot48_set_overlay_input_method: FnPtrPlaceholder,
    pub _slot49_get_overlay_mouse_scale: FnPtrPlaceholder,
    pub _slot50_set_overlay_mouse_scale: FnPtrPlaceholder,
    pub _slot51_compute_overlay_intersection: FnPtrPlaceholder,
    pub _slot52_is_hover_target_overlay: FnPtrPlaceholder,
    pub _slot53_set_overlay_intersection_mask: FnPtrPlaceholder,
    pub _slot54_trigger_laser_mouse_haptic_vibration: FnPtrPlaceholder,
    pub _slot55_set_overlay_cursor: FnPtrPlaceholder,
    pub _slot56_set_overlay_cursor_position_override: FnPtrPlaceholder,
    pub _slot57_clear_overlay_cursor_position_override: FnPtrPlaceholder,
    pub SetOverlayTexture: Option<
        unsafe extern "system" fn(
            ulOverlayHandle: VROverlayHandle_t,
            pTexture: *const Texture_t,
        ) -> i32,
    >,
    pub ClearOverlayTexture:
        Option<unsafe extern "system" fn(ulOverlayHandle: VROverlayHandle_t) -> i32>,
    pub SetOverlayRaw: Option<
        unsafe extern "system" fn(
            ulOverlayHandle: VROverlayHandle_t,
            pvBuffer: *mut c_void,
            unWidth: u32,
            unHeight: u32,
            unBytesPerPixel: u32,
        ) -> i32,
    >,
}

/// Flat function table matching `openvr_capi.h` `VR_IVRInput_FnTable` (`IVRInput_010`).
#[repr(C)]
pub struct VR_IVRInput_FnTable {
    pub SetActionManifestPath:
        Option<unsafe extern "system" fn(pchActionManifestPath: *const c_char) -> i32>,
    pub GetActionSetHandle: Option<
        unsafe extern "system" fn(
            pchActionSetName: *const c_char,
            pHandle: *mut VRActionSetHandle_t,
        ) -> i32,
    >,
    pub GetActionHandle: Option<
        unsafe extern "system" fn(
            pchActionName: *const c_char,
            pHandle: *mut VRActionHandle_t,
        ) -> i32,
    >,
    pub GetInputSourceHandle: Option<
        unsafe extern "system" fn(
            pchInputSourcePath: *const c_char,
            pHandle: *mut VRInputValueHandle_t,
        ) -> i32,
    >,
    pub UpdateActionState: Option<
        unsafe extern "system" fn(
            pSets: *mut VRActiveActionSet_t,
            unSizeOfVRSelectedActionSet: u32,
            unSetCount: u32,
        ) -> i32,
    >,
    pub GetDigitalActionData: Option<
        unsafe extern "system" fn(
            action: VRActionHandle_t,
            pActionData: *mut InputDigitalActionData_t,
            unActionDataSize: u32,
            ulRestrictToDevice: VRInputValueHandle_t,
        ) -> i32,
    >,
    pub GetAnalogActionData: Option<
        unsafe extern "system" fn(
            action: VRActionHandle_t,
            pActionData: *mut InputAnalogActionData_t,
            unActionDataSize: u32,
            ulRestrictToDevice: VRInputValueHandle_t,
        ) -> i32,
    >,
    pub GetPoseActionDataRelativeToNow: Option<
        unsafe extern "system" fn(
            action: VRActionHandle_t,
            eOrigin: i32,
            fPredictedSecondsFromNow: f32,
            pActionData: *mut InputPoseActionData_t,
            unActionDataSize: u32,
            ulRestrictToDevice: VRInputValueHandle_t,
        ) -> i32,
    >,
    pub GetPoseActionDataForNextFrame: Option<
        unsafe extern "system" fn(
            action: VRActionHandle_t,
            eOrigin: i32,
            pActionData: *mut InputPoseActionData_t,
            unActionDataSize: u32,
            ulRestrictToDevice: VRInputValueHandle_t,
        ) -> i32,
    >,
    pub _slot09: FnPtrPlaceholder,
    pub _slot10: FnPtrPlaceholder,
    pub _slot11: FnPtrPlaceholder,
    pub _slot12: FnPtrPlaceholder,
    pub _slot13: FnPtrPlaceholder,
    pub _slot14: FnPtrPlaceholder,
    pub _slot15: FnPtrPlaceholder,
    pub _slot16: FnPtrPlaceholder,
    pub _slot17: FnPtrPlaceholder,
    pub _slot18: FnPtrPlaceholder,
    pub _slot19: FnPtrPlaceholder,
    pub _slot20: FnPtrPlaceholder,
    pub TriggerHapticVibrationAction: Option<
        unsafe extern "system" fn(
            action: VRActionHandle_t,
            fStartSecondsFromNow: f32,
            fDurationSeconds: f32,
            fFrequency: f32,
            fAmplitude: f32,
            ulRestrictToDevice: VRInputValueHandle_t,
        ) -> i32,
    >,
}

/// Flat function table matching `openvr_capi.h` `VR_IVRApplications_FnTable` (`IVRApplications_007`).
#[repr(C)]
pub struct VR_IVRApplications_FnTable {
    pub AddApplicationManifest: Option<
        unsafe extern "system" fn(
            pchApplicationManifestFullPath: *const c_char,
            bTemporary: bool,
        ) -> i32,
    >,
    pub RemoveApplicationManifest:
        Option<unsafe extern "system" fn(pchApplicationManifestFullPath: *const c_char) -> i32>,
    pub _reserved: [*const c_void; 15],
    pub SetApplicationAutoLaunch:
        Option<unsafe extern "system" fn(pchAppKey: *const c_char, bAutoLaunch: bool) -> i32>,
    pub GetApplicationAutoLaunch:
        Option<unsafe extern "system" fn(pchAppKey: *const c_char) -> bool>,
}

type FnVrInitInternal2 = unsafe extern "C" fn(
    peError: *mut i32,
    eApplicationType: i32,
    pStartupInfo: *const c_char,
) -> u32;
type FnVrShutdownInternal = unsafe extern "C" fn();
type FnVrGetGenericInterface =
    unsafe extern "C" fn(pchInterfaceVersion: *const c_char, peError: *mut i32) -> *mut c_void;

/// Dynamically loaded `openvr_api.dll` holding resolved C entry points.
pub struct OpenVrLibrary {
    _library: Library,
    vr_init_internal2: FnVrInitInternal2,
    vr_shutdown_internal: FnVrShutdownInternal,
    vr_get_generic_interface: FnVrGetGenericInterface,
}

impl OpenVrLibrary {
    /// Dynamically loads `openvr_api.dll` from the standard DLL search path.
    pub fn load() -> VrResult<Self> {
        Self::load_from(Path::new(OPENVR_DLL_NAME))
    }

    /// Dynamically loads OpenVR from an explicit library path.
    pub fn load_from(path: &Path) -> VrResult<Self> {
        // SAFETY: Loading a dynamic library via libloading is safe as long as
        // the library's initialization routine does not violate Rust invariants.
        let library = unsafe { Library::new(path) }
            .map_err(|e| VrError::LibraryLoadFailed(format!("{}: {e}", path.display())))?;

        // SAFETY: Symbol signatures match OpenVR's exported C API in openvr_capi.h.
        let vr_init_internal2 = unsafe {
            *library
                .get::<FnVrInitInternal2>(b"VR_InitInternal2\0")
                .map_err(|_| VrError::SymbolNotFound("VR_InitInternal2".to_owned()))?
        };
        let vr_shutdown_internal = unsafe {
            *library
                .get::<FnVrShutdownInternal>(b"VR_ShutdownInternal\0")
                .map_err(|_| VrError::SymbolNotFound("VR_ShutdownInternal".to_owned()))?
        };
        let vr_get_generic_interface = unsafe {
            *library
                .get::<FnVrGetGenericInterface>(b"VR_GetGenericInterface\0")
                .map_err(|_| VrError::SymbolNotFound("VR_GetGenericInterface".to_owned()))?
        };

        Ok(Self {
            _library: library,
            vr_init_internal2,
            vr_shutdown_internal,
            vr_get_generic_interface,
        })
    }

    /// Calls `VR_InitInternal2` with the requested `EVRApplicationType`.
    ///
    /// # Safety
    /// Must be paired with [`Self::shutdown_internal`] on success.
    pub unsafe fn init_internal2(&self, app_type: i32) -> Result<u32, i32> {
        let mut err: i32 = VR_INIT_ERROR_NONE;
        // SAFETY: Valid pointer to `err`; `pStartupInfo` may be null per OpenVR spec.
        let token = unsafe { (self.vr_init_internal2)(&mut err, app_type, std::ptr::null()) };
        if err != VR_INIT_ERROR_NONE {
            Err(err)
        } else {
            Ok(token)
        }
    }

    /// Calls `VR_ShutdownInternal`.
    ///
    /// # Safety
    /// Must only be called after a successful [`Self::init_internal2`] call.
    pub unsafe fn shutdown_internal(&self) {
        // SAFETY: Caller guarantees OpenVR was initialized in this process.
        unsafe { (self.vr_shutdown_internal)() };
    }

    /// Resolves a flat `FnTable:*` interface pointer via `VR_GetGenericInterface`.
    ///
    /// # Safety
    /// Caller must ensure `T` matches the ABI layout of `version` and that
    /// OpenVR is currently initialized.
    pub unsafe fn get_generic_interface<T>(
        &self,
        version: &'static CStr,
        label: &'static str,
    ) -> VrResult<*const T> {
        let mut err: i32 = VR_INIT_ERROR_NONE;
        // SAFETY: `version` is NUL-terminated static CStr; `err` is valid out-pointer.
        let ptr = unsafe { (self.vr_get_generic_interface)(version.as_ptr(), &mut err) };
        if err != VR_INIT_ERROR_NONE || ptr.is_null() {
            return Err(VrError::InterfaceUnavailable {
                name: label,
                code: err,
            });
        }
        Ok(ptr.cast::<T>())
    }
}
