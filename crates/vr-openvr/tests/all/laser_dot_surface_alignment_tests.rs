use glam::{Affine3A, Quat, Vec3};
use vr_openvr::overlay::laser::{
    LASER_DOT_Z_OFFSET_METERS, is_rigid_transform, laser_dot_transform_on_surface,
};

#[test]
fn laser_dot_transform_on_surface_aligns_to_oblique_and_x_aligned_normals() {
    let beam = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(0.35) * Quat::from_rotation_x(-0.2),
        Vec3::new(0.2, 1.2, -0.5),
    );
    let hit = Vec3::new(-0.3, 1.4, -1.8);

    // Oblique unnormalized surface normal must be normalized and used as dot Z axis.
    let oblique = Vec3::new(1.2, 0.6, 1.5);
    let expected_z = oblique.normalize();
    let tf = laser_dot_transform_on_surface(beam, hit, Some(oblique));
    assert!(
        is_rigid_transform(tf),
        "oblique normal transform must be rigid"
    );
    assert!((Vec3::from(tf.matrix3.z_axis) - expected_z).length() < 1e-5);
    let expected_pos = hit + expected_z * LASER_DOT_Z_OFFSET_METERS;
    assert!((Vec3::from(tf.translation) - expected_pos).length() < 1e-5);

    // X-parallel surface normal exercises the seed_x -> Vec3::Y branch.
    let tf_x = laser_dot_transform_on_surface(beam, hit, Some(Vec3::X));
    assert!(
        is_rigid_transform(tf_x),
        "X-aligned normal transform must be rigid"
    );
    assert!((Vec3::from(tf_x.matrix3.z_axis) - Vec3::X).length() < 1e-5);
    assert!(
        (Vec3::from(tf_x.translation) - (hit + Vec3::X * LASER_DOT_Z_OFFSET_METERS)).length()
            < 1e-5
    );
}

#[test]
fn laser_dot_transform_on_surface_falls_back_on_nan_and_zero_normals() {
    let beam = Affine3A::from_rotation_translation(
        Quat::from_rotation_z(0.4) * Quat::from_rotation_x(0.3),
        Vec3::new(0.0, 1.0, 0.0),
    );
    let hit = Vec3::new(0.5, 1.1, -2.0);
    let fallback_z = Vec3::from(beam.matrix3.y_axis).normalize();
    let expected_pos = hit + fallback_z * LASER_DOT_Z_OFFSET_METERS;

    for invalid in [Some(Vec3::NAN), Some(Vec3::ZERO), None] {
        let tf = laser_dot_transform_on_surface(beam, hit, invalid);
        assert!(tf.is_finite(), "transform must be finite for {invalid:?}");
        assert!(
            is_rigid_transform(tf),
            "transform must be rigid for {invalid:?}"
        );
        assert!(
            (Vec3::from(tf.matrix3.z_axis) - fallback_z).length() < 1e-5,
            "fallback Z mismatch for {invalid:?}"
        );
        assert!(
            (Vec3::from(tf.translation) - expected_pos).length() < 1e-5,
            "fallback translation mismatch for {invalid:?}"
        );
    }
}
