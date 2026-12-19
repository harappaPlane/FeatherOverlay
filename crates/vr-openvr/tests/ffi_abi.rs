use std::mem::{align_of, offset_of, size_of};
use std::sync::Arc;

use vr_openvr::openvr_capi::{
    PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT, PROP_DEVICE_IS_CHARGING_BOOL,
    PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL, VR_IVRApplications_FnTable, VR_IVRInput_FnTable,
    VR_IVROverlay_FnTable, VR_IVRSystem_FnTable, VR_OVERLAY_FLAG_IS_PREMULTIPLIED, VREvent_t,
};
use vr_openvr::{OverlayManager, VrContext, VrResult};

const PTR: usize = size_of::<*const ()>();

#[test]
fn overlay_fntable_slots_match_openvr_v2_5_1() {
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, CreateOverlay), PTR);
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, DestroyOverlay), 2 * PTR);
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, SetOverlayFlag), 10 * PTR);
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, SetOverlayAlpha), 15 * PTR);
    assert_eq!(
        offset_of!(VR_IVROverlay_FnTable, SetOverlaySortOrder),
        19 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVROverlay_FnTable, SetOverlayWidthInMeters),
        21 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVROverlay_FnTable, SetOverlayTextureBounds),
        29 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVROverlay_FnTable, SetOverlayTransformAbsolute),
        32 * PTR
    );
    assert_eq!(
        offset_of!(
            VR_IVROverlay_FnTable,
            SetOverlayTransformTrackedDeviceRelative
        ),
        34 * PTR
    );
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, ShowOverlay), 41 * PTR);
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, HideOverlay), 42 * PTR);
    assert_eq!(
        offset_of!(VR_IVROverlay_FnTable, SetOverlayTexture),
        58 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVROverlay_FnTable, ClearOverlayTexture),
        59 * PTR
    );
    assert_eq!(offset_of!(VR_IVROverlay_FnTable, SetOverlayRaw), 60 * PTR);
}

#[test]
fn system_input_and_applications_fntable_slots_match_openvr_v2_5_1() {
    assert_eq!(offset_of!(VR_IVRSystem_FnTable, GetDXGIOutputInfo), 7 * PTR);
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetDeviceToAbsoluteTrackingPose),
        11 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetTrackedDeviceIndexForControllerRole),
        17 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetControllerRoleForTrackedDeviceIndex),
        18 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetTrackedDeviceClass),
        19 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, IsTrackedDeviceConnected),
        20 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetBoolTrackedDeviceProperty),
        21 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetFloatTrackedDeviceProperty),
        22 * PTR
    );
    assert_eq!(offset_of!(VR_IVRSystem_FnTable, PollNextEvent), 29 * PTR);
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, AcknowledgeQuit_Exiting),
        43 * PTR
    );

    assert_eq!(offset_of!(VR_IVRInput_FnTable, SetActionManifestPath), 0);
    assert_eq!(offset_of!(VR_IVRInput_FnTable, GetActionSetHandle), PTR);
    assert_eq!(offset_of!(VR_IVRInput_FnTable, GetActionHandle), 2 * PTR);
    assert_eq!(
        offset_of!(VR_IVRInput_FnTable, GetInputSourceHandle),
        3 * PTR
    );
    assert_eq!(offset_of!(VR_IVRInput_FnTable, UpdateActionState), 4 * PTR);
    assert_eq!(
        offset_of!(VR_IVRInput_FnTable, GetDigitalActionData),
        5 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRInput_FnTable, GetAnalogActionData),
        6 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRInput_FnTable, GetPoseActionDataRelativeToNow),
        7 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRInput_FnTable, GetPoseActionDataForNextFrame),
        8 * PTR
    );

    assert_eq!(
        offset_of!(VR_IVRApplications_FnTable, AddApplicationManifest),
        0
    );
    assert_eq!(
        offset_of!(VR_IVRApplications_FnTable, RemoveApplicationManifest),
        PTR
    );
    assert_eq!(
        offset_of!(VR_IVRApplications_FnTable, SetApplicationAutoLaunch),
        17 * PTR
    );
    assert_eq!(
        offset_of!(VR_IVRApplications_FnTable, GetApplicationAutoLaunch),
        18 * PTR
    );
}

#[test]
fn vr_event_layout_and_openvr_constants_match_spec() {
    assert_eq!(size_of::<VREvent_t>(), 64);
    assert_eq!(align_of::<VREvent_t>(), 8);
    assert_eq!(offset_of!(VREvent_t, eventType), 0);
    assert_eq!(offset_of!(VREvent_t, trackedDeviceIndex), 4);
    assert_eq!(offset_of!(VREvent_t, eventAgeSeconds), 8);
    assert_eq!(offset_of!(VREvent_t, data), 16);

    assert_eq!(PROP_DEVICE_IS_CHARGING_BOOL, 1011);
    assert_eq!(PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT, 1012);
    assert_eq!(PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL, 1026);
    assert_eq!(VR_OVERLAY_FLAG_IS_PREMULTIPLIED, 1 << 21);
    assert_eq!(VR_OVERLAY_FLAG_IS_PREMULTIPLIED, 2_097_152);
}

#[test]
fn overlay_manager_owns_arc_context_and_exposes_dot_and_clear_all() {
    let _ctor: fn(Arc<VrContext>) -> VrResult<OverlayManager> = OverlayManager::new;
    let _clear_all: fn(&OverlayManager) -> VrResult<()> = OverlayManager::clear_all_textures;
    let _dot_handle: fn(&OverlayManager) -> u64 = OverlayManager::laser_dot_handle;
}
