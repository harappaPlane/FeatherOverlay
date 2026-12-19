use glam::{Affine3A, Mat3, Vec3};

use crate::context::VrContext;
use crate::openvr_capi::{
    HmdMatrix34_t, K_UN_MAX_TRACKED_DEVICE_COUNT, K_UN_TRACKED_DEVICE_INDEX_HMD,
    K_UN_TRACKED_DEVICE_INDEX_INVALID, TRACKED_CONTROLLER_ROLE_LEFT_HAND,
    TRACKED_CONTROLLER_ROLE_RIGHT_HAND, TRACKING_UNIVERSE_STANDING, TrackedDevicePose_t,
};

/// Converts an OpenVR row-major 3x4 `HmdMatrix34_t` into a `glam::Affine3A`.
///
/// OpenVR stores basis columns `(X, Y, Z)` in columns `0..3` and translation in column `3`.
#[must_use]
pub fn hmd_matrix34_to_affine(m: &HmdMatrix34_t) -> Affine3A {
    let x_axis = Vec3::new(m.m[0][0], m.m[1][0], m.m[2][0]);
    let y_axis = Vec3::new(m.m[0][1], m.m[1][1], m.m[2][1]);
    let z_axis = Vec3::new(m.m[0][2], m.m[1][2], m.m[2][2]);
    let translation = Vec3::new(m.m[0][3], m.m[1][3], m.m[2][3]);
    Affine3A::from_mat3_translation(Mat3::from_cols(x_axis, y_axis, z_axis), translation)
}

/// Converts a `glam::Affine3A` into an OpenVR row-major 3x4 `HmdMatrix34_t`.
#[must_use]
pub fn affine_to_hmd_matrix34(a: Affine3A) -> HmdMatrix34_t {
    let x = a.matrix3.x_axis;
    let y = a.matrix3.y_axis;
    let z = a.matrix3.z_axis;
    let t = a.translation;
    HmdMatrix34_t {
        m: [
            [x.x, y.x, z.x, t.x],
            [x.y, y.y, z.y, t.y],
            [x.z, y.z, z.z, t.z],
        ],
    }
}

/// Extracts a world-space `Affine3A` from a `TrackedDevicePose_t` if valid and connected.
#[must_use]
pub fn tracked_pose_to_affine(pose: &TrackedDevicePose_t) -> Option<Affine3A> {
    if pose.bPoseIsValid == 0 || pose.bDeviceIsConnected == 0 {
        return None;
    }
    let affine = hmd_matrix34_to_affine(&pose.mDeviceToAbsoluteTracking);
    if !affine.is_finite() {
        return None;
    }
    Some(affine)
}

/// Polls the current HMD standing-universe pose via `IVRSystem::GetDeviceToAbsoluteTrackingPose`.
#[must_use]
pub fn poll_hmd_pose(ctx: &VrContext) -> Option<Affine3A> {
    // SAFETY: `system_fn` is valid for the lifetime of `ctx`.
    let sys = unsafe { &*ctx.system_fn() };
    let get_poses = sys.GetDeviceToAbsoluteTrackingPose?;

    let mut poses = [TrackedDevicePose_t::default(); 1];
    // SAFETY: `poses` has length 1 (index 0 is always HMD).
    unsafe {
        get_poses(
            TRACKING_UNIVERSE_STANDING,
            0.0,
            poses.as_mut_ptr(),
            poses.len() as u32,
        );
    }
    tracked_pose_to_affine(&poses[K_UN_TRACKED_DEVICE_INDEX_HMD as usize])
}

fn pose_at(poses: &[TrackedDevicePose_t], idx: u32) -> Option<Affine3A> {
    if idx as usize >= K_UN_MAX_TRACKED_DEVICE_COUNT {
        return None;
    }
    poses.get(idx as usize).and_then(tracked_pose_to_affine)
}

/// Extracts `(hmd, left_raw, right_raw)` raw poses from a tracked-device pose slice.
#[must_use]
pub fn extract_raw_poses(
    poses: &[TrackedDevicePose_t],
    left_idx: u32,
    right_idx: u32,
) -> (Option<Affine3A>, Option<Affine3A>, Option<Affine3A>) {
    (
        pose_at(poses, K_UN_TRACKED_DEVICE_INDEX_HMD),
        pose_at(poses, left_idx),
        pose_at(poses, right_idx),
    )
}

/// Polls HMD and both controller raw (`/pose/raw`) poses in a single OpenVR call.
#[must_use]
pub fn poll_device_poses(
    ctx: &VrContext,
) -> (Option<Affine3A>, Option<Affine3A>, Option<Affine3A>) {
    // SAFETY: `system_fn` is valid for the lifetime of `ctx`.
    let sys = unsafe { &*ctx.system_fn() };
    let Some(get_poses) = sys.GetDeviceToAbsoluteTrackingPose else {
        return (None, None, None);
    };
    let (left_idx, right_idx) = match sys.GetTrackedDeviceIndexForControllerRole {
        Some(get_idx) => {
            // SAFETY: function pointers from `VR_IVRSystem_FnTable` are valid for `ctx`.
            let left = unsafe { get_idx(TRACKED_CONTROLLER_ROLE_LEFT_HAND) };
            let right = unsafe { get_idx(TRACKED_CONTROLLER_ROLE_RIGHT_HAND) };
            (left, right)
        }
        None => (
            K_UN_TRACKED_DEVICE_INDEX_INVALID,
            K_UN_TRACKED_DEVICE_INDEX_INVALID,
        ),
    };

    let mut poses = [TrackedDevicePose_t::default(); K_UN_MAX_TRACKED_DEVICE_COUNT];
    // SAFETY: `poses` is a valid contiguous buffer of `K_UN_MAX_TRACKED_DEVICE_COUNT` entries.
    unsafe {
        get_poses(
            TRACKING_UNIVERSE_STANDING,
            0.0,
            poses.as_mut_ptr(),
            poses.len() as u32,
        );
    }
    extract_raw_poses(&poses, left_idx, right_idx)
}
