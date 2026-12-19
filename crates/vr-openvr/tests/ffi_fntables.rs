use std::mem::{offset_of, size_of};

use vr_openvr::openvr_capi::{
    VR_IVRApplications_FnTable, VR_IVRInput_FnTable, VR_IVROverlay_FnTable, VR_IVRSystem_FnTable,
};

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
