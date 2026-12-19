use std::mem::{align_of, offset_of, size_of};
use std::sync::Arc;

use glam::{Affine3A, Vec3};
use vr_openvr::input::pose::{affine_to_hmd_matrix34, tracked_pose_to_affine};
use vr_openvr::openvr_capi::{
    HmdMatrix34_t, HmdVector3_t, InputAnalogActionData_t, InputDigitalActionData_t,
    InputPoseActionData_t, PROP_DEVICE_BATTERY_PERCENTAGE_FLOAT, PROP_DEVICE_IS_CHARGING_BOOL,
    PROP_DEVICE_PROVIDES_BATTERY_STATUS_BOOL, Texture_t, TrackedDevicePose_t,
    VR_OVERLAY_FLAG_IS_PREMULTIPLIED, VRActiveActionSet_t, VREvent_t, VRTextureBounds_t,
};
use vr_openvr::{OverlayManager, VrContext, VrResult};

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
fn win64_pack8_layouts_match_openvr_c_api() {
    macro_rules! layout {
        ($t:ty, $size:expr, $align:expr) => {
            assert_eq!(
                (size_of::<$t>(), align_of::<$t>()),
                ($size, $align),
                stringify!($t)
            )
        };
    }
    layout!(HmdMatrix34_t, 48, 4);
    assert_eq!(offset_of!(HmdMatrix34_t, m), 0);
    layout!(HmdVector3_t, 12, 4);
    assert_eq!(offset_of!(HmdVector3_t, v), 0);
    layout!(TrackedDevicePose_t, 80, 4);
    assert_eq!(
        offset_of!(TrackedDevicePose_t, mDeviceToAbsoluteTracking),
        0
    );
    assert_eq!(offset_of!(TrackedDevicePose_t, vVelocity), 48);
    assert_eq!(offset_of!(TrackedDevicePose_t, vAngularVelocity), 60);
    assert_eq!(offset_of!(TrackedDevicePose_t, eTrackingResult), 72);
    assert_eq!(offset_of!(TrackedDevicePose_t, bPoseIsValid), 76);
    assert_eq!(offset_of!(TrackedDevicePose_t, bDeviceIsConnected), 77);
    layout!(Texture_t, 16, 8);
    assert_eq!(offset_of!(Texture_t, handle), 0);
    assert_eq!(offset_of!(Texture_t, eType), 8);
    assert_eq!(offset_of!(Texture_t, eColorSpace), 12);
    layout!(VRTextureBounds_t, 16, 4);
    assert_eq!(offset_of!(VRTextureBounds_t, uMin), 0);
    assert_eq!(offset_of!(VRTextureBounds_t, vMin), 4);
    assert_eq!(offset_of!(VRTextureBounds_t, uMax), 8);
    assert_eq!(offset_of!(VRTextureBounds_t, vMax), 12);
    layout!(VREvent_t, 64, 8);
    assert_eq!(offset_of!(VREvent_t, eventType), 0);
    assert_eq!(offset_of!(VREvent_t, trackedDeviceIndex), 4);
    assert_eq!(offset_of!(VREvent_t, eventAgeSeconds), 8);
    assert_eq!(offset_of!(VREvent_t, data), 16);
    layout!(VRActiveActionSet_t, 32, 8);
    assert_eq!(offset_of!(VRActiveActionSet_t, ulActionSet), 0);
    assert_eq!(offset_of!(VRActiveActionSet_t, ulRestrictedToDevice), 8);
    assert_eq!(offset_of!(VRActiveActionSet_t, ulSecondaryActionSet), 16);
    assert_eq!(offset_of!(VRActiveActionSet_t, unPadding), 24);
    assert_eq!(offset_of!(VRActiveActionSet_t, nPriority), 28);
    layout!(InputDigitalActionData_t, 24, 8);
    assert_eq!(offset_of!(InputDigitalActionData_t, bActive), 0);
    assert_eq!(offset_of!(InputDigitalActionData_t, activeOrigin), 8);
    assert_eq!(offset_of!(InputDigitalActionData_t, bState), 16);
    assert_eq!(offset_of!(InputDigitalActionData_t, bChanged), 17);
    assert_eq!(offset_of!(InputDigitalActionData_t, fUpdateTime), 20);
    layout!(InputAnalogActionData_t, 48, 8);
    assert_eq!(offset_of!(InputAnalogActionData_t, bActive), 0);
    assert_eq!(offset_of!(InputAnalogActionData_t, activeOrigin), 8);
    assert_eq!(offset_of!(InputAnalogActionData_t, x), 16);
    assert_eq!(offset_of!(InputAnalogActionData_t, y), 20);
    assert_eq!(offset_of!(InputAnalogActionData_t, z), 24);
    assert_eq!(offset_of!(InputAnalogActionData_t, deltaX), 28);
    assert_eq!(offset_of!(InputAnalogActionData_t, deltaY), 32);
    assert_eq!(offset_of!(InputAnalogActionData_t, deltaZ), 36);
    assert_eq!(offset_of!(InputAnalogActionData_t, fUpdateTime), 40);
    layout!(InputPoseActionData_t, 96, 8);
    assert_eq!(offset_of!(InputPoseActionData_t, bActive), 0);
    assert_eq!(offset_of!(InputPoseActionData_t, activeOrigin), 8);
    assert_eq!(offset_of!(InputPoseActionData_t, pose), 16);
}

#[test]
fn tracked_pose_to_affine_accepts_truthy_nonzero_bytes_and_rejects_zero() {
    let expected = Affine3A::from_translation(Vec3::new(0.25, 1.5, -0.4));
    let mut raw = TrackedDevicePose_t {
        mDeviceToAbsoluteTracking: affine_to_hmd_matrix34(expected),
        bPoseIsValid: 0x02,
        bDeviceIsConnected: 0xFF,
        ..TrackedDevicePose_t::default()
    };
    let decoded = tracked_pose_to_affine(&raw).expect("truthy flag bytes must be accepted");
    assert!((Vec3::from(decoded.translation) - Vec3::from(expected.translation)).length() < 1e-5);
    raw.bPoseIsValid = 0;
    assert!(tracked_pose_to_affine(&raw).is_none());
    raw.bPoseIsValid = 0x02;
    raw.bDeviceIsConnected = 0;
    assert!(tracked_pose_to_affine(&raw).is_none());
}

#[test]
fn overlay_manager_owns_arc_context_and_exposes_dot_and_clear_all() {
    let _ctor: fn(Arc<VrContext>) -> VrResult<OverlayManager> = OverlayManager::new;
    let _clear_all: fn(&OverlayManager) -> VrResult<()> = OverlayManager::clear_all_textures;
    let _dot_handle: fn(&OverlayManager) -> u64 = OverlayManager::laser_dot_handle;
}
