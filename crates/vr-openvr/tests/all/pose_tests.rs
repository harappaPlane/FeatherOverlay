use glam::{Affine3A, Quat, Vec3};
use vr_openvr::input::pose::{
    affine_to_hmd_matrix34, extract_raw_poses, hmd_matrix34_to_affine, required_pose_array_len,
    tracked_pose_to_affine,
};
use vr_openvr::openvr_capi::{
    HmdMatrix34_t, K_UN_TRACKED_DEVICE_INDEX_INVALID, TrackedDevicePose_t,
};

fn assert_affine_close(a: Affine3A, b: Affine3A, eps: f32) {
    assert!((a.matrix3.x_axis - b.matrix3.x_axis).length() <= eps);
    assert!((a.matrix3.y_axis - b.matrix3.y_axis).length() <= eps);
    assert!((a.matrix3.z_axis - b.matrix3.z_axis).length() <= eps);
    assert!((a.translation - b.translation).length() <= eps);
}

#[test]
fn hmd_matrix34_affine_roundtrip_orthogonal_and_right_handed() {
    let identity = hmd_matrix34_to_affine(&HmdMatrix34_t {
        m: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
    });
    assert_affine_close(identity, Affine3A::IDENTITY, 1e-6);

    let rot = Quat::from_euler(glam::EulerRot::YXZ, 0.73, -0.41, 1.15);
    let trans = Vec3::new(-1.25, 1.82, -2.40);
    let orig = Affine3A::from_rotation_translation(rot, trans);

    let mat = affine_to_hmd_matrix34(orig);
    // Row-major 3x4 layout: translation occupies column 3.
    assert!((mat.m[0][3] - trans.x).abs() < 1e-6);
    assert!((mat.m[1][3] - trans.y).abs() < 1e-6);
    assert!((mat.m[2][3] - trans.z).abs() < 1e-6);

    let back = hmd_matrix34_to_affine(&mat);
    assert_affine_close(orig, back, 1e-6);

    // Verify right-handed orthonormal rotation basis is preserved.
    let x = back.matrix3.x_axis;
    let y = back.matrix3.y_axis;
    let z = back.matrix3.z_axis;
    assert!((x.length() - 1.0).abs() < 1e-6);
    assert!((y.length() - 1.0).abs() < 1e-6);
    assert!((z.length() - 1.0).abs() < 1e-6);
    assert!(x.dot(y).abs() < 1e-6);
    assert!(y.dot(z).abs() < 1e-6);
    assert!((x.cross(y) - z).length() < 1e-6);
    assert!((back.matrix3.determinant() - 1.0).abs() < 1e-6);

    // Reverse round-trip starting from HmdMatrix34_t.
    let mat2 = affine_to_hmd_matrix34(back);
    for r in 0..3 {
        for c in 0..4 {
            assert!((mat.m[r][c] - mat2.m[r][c]).abs() < 1e-6);
        }
    }
}

#[test]
fn tracked_pose_to_affine_validates_flags_and_finiteness() {
    let valid_affine = Affine3A::from_translation(Vec3::new(0.1, 1.5, -0.3));
    let mut pose = TrackedDevicePose_t {
        mDeviceToAbsoluteTracking: affine_to_hmd_matrix34(valid_affine),
        bPoseIsValid: 1,
        bDeviceIsConnected: 1,
        ..TrackedDevicePose_t::default()
    };
    assert_affine_close(tracked_pose_to_affine(&pose).unwrap(), valid_affine, 1e-6);

    pose.bPoseIsValid = 0;
    assert!(tracked_pose_to_affine(&pose).is_none());

    pose.bPoseIsValid = 1;
    pose.bDeviceIsConnected = 0;
    assert!(tracked_pose_to_affine(&pose).is_none());

    pose.bDeviceIsConnected = 1;
    pose.mDeviceToAbsoluteTracking.m[0][3] = f32::NAN;
    assert!(tracked_pose_to_affine(&pose).is_none());

    pose.mDeviceToAbsoluteTracking.m[0][3] = f32::INFINITY;
    assert!(tracked_pose_to_affine(&pose).is_none());
}

#[test]
fn extract_raw_poses_maps_valid_devices_and_rejects_invalid() {
    let mk = |p| TrackedDevicePose_t {
        mDeviceToAbsoluteTracking: affine_to_hmd_matrix34(Affine3A::from_translation(p)),
        bPoseIsValid: 1,
        bDeviceIsConnected: 1,
        ..TrackedDevicePose_t::default()
    };
    let hp = Vec3::new(0.0, 1.6, 0.0);
    let lp = Vec3::new(-0.2, 1.2, -0.4);
    let rp = Vec3::new(0.25, 1.15, -0.35);
    let poses = [mk(hp), mk(lp), mk(rp)];
    let (h, l, r) = extract_raw_poses(&poses, 1, 2);
    assert_eq!(Vec3::from(h.unwrap().translation), hp);
    assert_eq!(Vec3::from(l.unwrap().translation), lp);
    assert_eq!(Vec3::from(r.unwrap().translation), rp);

    let (h, l, r) = extract_raw_poses(&poses, K_UN_TRACKED_DEVICE_INDEX_INVALID, 99);
    assert!(h.is_some() && l.is_none() && r.is_none());
    let mut disc = poses;
    disc[1].bPoseIsValid = 0;
    disc[2].bDeviceIsConnected = 0;
    let (_, l, r) = extract_raw_poses(&disc, 1, 2);
    assert!(l.is_none() && r.is_none());
    let empty: [TrackedDevicePose_t; 0] = [];
    assert!(extract_raw_poses(&empty, 0, 0).0.is_none());
}

#[test]
fn required_pose_array_len_clamps_to_valid_range() {
    assert_eq!(
        required_pose_array_len(
            K_UN_TRACKED_DEVICE_INDEX_INVALID,
            K_UN_TRACKED_DEVICE_INDEX_INVALID
        ),
        1
    );
    assert_eq!(required_pose_array_len(1, 2), 3);
    assert_eq!(
        required_pose_array_len(5, K_UN_TRACKED_DEVICE_INDEX_INVALID),
        6
    );
    assert_eq!(required_pose_array_len(63, 2), 64);
    assert_eq!(required_pose_array_len(64, 2), 3);
}
