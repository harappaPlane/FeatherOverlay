use domain::{
    LASER_WIDTH_METERS, MAX_RAY_LENGTH,
    math::{compute_laser_visual, ray_intersect_overlay},
};
use glam::{Affine3A, Mat3, Quat, Vec3};
use vr_openvr::input::pose::{
    affine_to_hmd_matrix34, extract_raw_poses, hmd_matrix34_to_affine, tracked_pose_to_affine,
};
use vr_openvr::openvr_capi::{
    HmdMatrix34_t, K_UN_TRACKED_DEVICE_INDEX_INVALID, TrackedDevicePose_t,
};
use vr_openvr::overlay::laser::{
    LASER_DOT_Z_OFFSET_METERS, LASER_QUAD_MAX_LENGTH_METERS, LASER_QUAD_WIDTH_METERS,
    LASER_TEX_HEIGHT, LASER_TEX_WIDTH, is_rigid_transform, laser_bounds_from_distance,
    laser_dot_transform, laser_texture_bounds,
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
        bPoseIsValid: true,
        bDeviceIsConnected: true,
        ..TrackedDevicePose_t::default()
    };
    assert_affine_close(tracked_pose_to_affine(&pose).unwrap(), valid_affine, 1e-6);

    pose.bPoseIsValid = false;
    assert!(tracked_pose_to_affine(&pose).is_none());

    pose.bPoseIsValid = true;
    pose.bDeviceIsConnected = false;
    assert!(tracked_pose_to_affine(&pose).is_none());

    pose.bDeviceIsConnected = true;
    pose.mDeviceToAbsoluteTracking.m[0][3] = f32::NAN;
    assert!(tracked_pose_to_affine(&pose).is_none());

    pose.mDeviceToAbsoluteTracking.m[0][3] = f32::INFINITY;
    assert!(tracked_pose_to_affine(&pose).is_none());
}

#[test]
fn laser_uv_sliding_window_boundaries_and_clamp() {
    assert!((LASER_QUAD_WIDTH_METERS - LASER_WIDTH_METERS).abs() < 1e-6);
    assert!((LASER_QUAD_MAX_LENGTH_METERS - MAX_RAY_LENGTH).abs() < 1e-6);
    assert_eq!((LASER_TEX_WIDTH, LASER_TEX_HEIGHT), (2, 4000));

    for r in [0.0_f32, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
        let b = laser_texture_bounds(r);
        assert_eq!((b.uMin, b.uMax), (0.0, 1.0));
        assert!(
            (b.vMax - b.vMin - 0.5).abs() < 1e-6,
            "span != 0.5 for r={r}"
        );
        // OpenVR quad height = width * (tex_h * |vMax - vMin|) / (tex_w * |uMax - uMin|).
        let eff_height = LASER_QUAD_WIDTH_METERS
            * (LASER_TEX_HEIGHT as f32 * (b.vMax - b.vMin).abs())
            / (LASER_TEX_WIDTH as f32 * (b.uMax - b.uMin).abs());
        assert!(
            (eff_height - MAX_RAY_LENGTH).abs() < 1e-5,
            "effective laser quad height {eff_height} != {MAX_RAY_LENGTH} for r={r}"
        );
    }

    let r0 = laser_texture_bounds(0.0);
    assert_eq!((r0.vMin, r0.vMax), (0.5, 1.0));
    let r_mid = laser_texture_bounds(0.5);
    assert!((r_mid.vMin - 0.25).abs() < 1e-6 && (r_mid.vMax - 0.75).abs() < 1e-6);
    let r1 = laser_texture_bounds(1.0);
    assert_eq!((r1.vMin, r1.vMax), (0.0, 0.5));

    // Distance helpers and non-finite / out-of-range clamping.
    for b in [
        laser_bounds_from_distance(0.0),
        laser_bounds_from_distance(-1.5),
        laser_bounds_from_distance(f32::NAN),
        laser_texture_bounds(-0.2),
        laser_texture_bounds(f32::INFINITY),
    ] {
        assert_eq!((b.uMin, b.vMin, b.uMax, b.vMax), (0.0, 0.5, 1.0, 1.0));
    }
    let mid = laser_bounds_from_distance(2.0);
    assert!((mid.vMin - 0.25).abs() < 1e-6 && (mid.vMax - 0.75).abs() < 1e-6);
    for b in [
        laser_bounds_from_distance(MAX_RAY_LENGTH),
        laser_bounds_from_distance(MAX_RAY_LENGTH + 6.0),
        laser_texture_bounds(1.7),
    ] {
        assert!((b.vMin - 0.0).abs() < 1e-6 && (b.vMax - 0.5).abs() < 1e-6);
    }
}

#[test]
fn laser_transform_rejects_non_uniform_scale_and_matches_domain_visual() {
    let rigid =
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.5), Vec3::new(0.2, 1.2, -0.8));
    assert!(is_rigid_transform(rigid));

    let non_uniform = Affine3A::from_scale(Vec3::new(1.0, 2.5, 1.0));
    assert!(!is_rigid_transform(non_uniform));

    let uniform_scaled = Affine3A::from_scale(Vec3::splat(2.0));
    assert!(!is_rigid_transform(uniform_scaled));

    let sheared = Affine3A::from_mat3_translation(
        Mat3::from_cols(Vec3::X, Vec3::new(0.3, 1.0, 0.0).normalize(), Vec3::Z),
        Vec3::ZERO,
    );
    assert!(!is_rigid_transform(sheared));
    assert!(!is_rigid_transform(Affine3A::from_translation(Vec3::NAN)));

    // Verify domain's LaserVisual produces a rigid quad cropped via UV bounds.
    let overlay_pose = Affine3A::from_translation(Vec3::new(0.0, 1.4, -2.0));
    let hit = ray_intersect_overlay(
        Vec3::new(0.0, 1.4, 0.0),
        Vec3::NEG_Z,
        overlay_pose,
        1.2,
        0.675,
    );
    let visual = compute_laser_visual(
        Vec3::new(0.0, 1.4, 0.0),
        Vec3::NEG_Z,
        Vec3::new(0.0, 1.6, 0.2),
        hit,
    );
    assert!(visual.visible);
    assert!(is_rigid_transform(visual.transform));
    let bounds = laser_texture_bounds(visual.v_max);
    assert!((bounds.vMin - 0.25).abs() < 1e-5);
    assert!((bounds.vMax - 0.75).abs() < 1e-5);
    assert!((bounds.vMax - bounds.vMin - 0.5).abs() < 1e-5);

    let hit_pt = visual.hit_point.expect("ray hit must carry hit_point");
    let dot_xf = laser_dot_transform(visual.transform, hit_pt);
    assert!(is_rigid_transform(dot_xf) && dot_xf.matrix3.determinant() > 0.99);
    let dot_z = Vec3::from(dot_xf.matrix3.z_axis);
    // Dot normal must face -ray_dir (+Z), not lie perpendicular to the overlay.
    assert!(dot_z.dot(-Vec3::NEG_Z) > 0.999, "dot normal {dot_z:?}");
    let expected_dot = hit_pt + Vec3::Z * LASER_DOT_Z_OFFSET_METERS;
    assert!((Vec3::from(dot_xf.translation) - expected_dot).length() < 1e-5);
    assert!(dot_xf.translation.z > hit_pt.z);
}

#[test]
fn extract_raw_poses_maps_valid_devices_and_rejects_invalid() {
    let mk = |p| TrackedDevicePose_t {
        mDeviceToAbsoluteTracking: affine_to_hmd_matrix34(Affine3A::from_translation(p)),
        bPoseIsValid: true,
        bDeviceIsConnected: true,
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
    disc[1].bPoseIsValid = false;
    disc[2].bDeviceIsConnected = false;
    let (_, l, r) = extract_raw_poses(&disc, 1, 2);
    assert!(l.is_none() && r.is_none());
    let empty: [TrackedDevicePose_t; 0] = [];
    assert!(extract_raw_poses(&empty, 0, 0).0.is_none());
}
