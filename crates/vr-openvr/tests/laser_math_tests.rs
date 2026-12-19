use domain::{
    LASER_WIDTH_METERS, MAX_RAY_LENGTH,
    math::{compute_laser_visual, ray_intersect_overlay},
};
use glam::{Affine3A, Mat3, Quat, Vec3};
use vr_openvr::overlay::laser::{
    LASER_DOT_Z_OFFSET_METERS, LASER_QUAD_MAX_LENGTH_METERS, LASER_QUAD_WIDTH_METERS,
    LASER_TEX_HEIGHT, LASER_TEX_WIDTH, is_rigid_transform, laser_bounds_from_distance,
    laser_dot_transform, laser_texture_bounds,
};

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
