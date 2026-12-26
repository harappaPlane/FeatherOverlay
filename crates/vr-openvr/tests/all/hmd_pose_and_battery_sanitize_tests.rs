use glam::{Affine3A, Mat3, Vec3};
use vr_openvr::{resolve_hmd_pose, sanitize_battery_sample};

#[test]
fn resolve_hmd_pose_holds_last_valid_pose_on_tracking_loss() {
    let mut last = Affine3A::IDENTITY;
    assert_eq!(
        resolve_hmd_pose(None, &mut last),
        Affine3A::IDENTITY,
        "tracking loss before any valid sample holds the identity baseline"
    );

    let p1 = Affine3A::from_translation(Vec3::new(0.2, 1.65, -0.3));
    assert_eq!(resolve_hmd_pose(Some(p1), &mut last), p1);
    assert_eq!(last, p1);

    // Multi-tick tracking loss: None must hold p1, never snap back to floor origin.
    for tick in 0..5 {
        let held = resolve_hmd_pose(None, &mut last);
        assert_eq!(
            held, p1,
            "tick {tick}: tracking loss must hold last valid pose"
        );
        assert_eq!(
            last, p1,
            "tick {tick}: last valid pose must not be overwritten"
        );
        assert_ne!(held, Affine3A::IDENTITY, "must not snap to floor origin");
    }

    // Non-finite poses (NaN / Inf) must be rejected as invalid samples.
    let non_finite = [
        Affine3A::from_translation(Vec3::NAN),
        Affine3A::from_translation(Vec3::new(f32::INFINITY, 1.6, 0.0)),
        Affine3A::from_mat3_translation(
            Mat3::from_cols(Vec3::X, Vec3::Y, Vec3::new(f32::NAN, 0.0, 1.0)),
            Vec3::ZERO,
        ),
    ];
    for bad in non_finite {
        assert_eq!(resolve_hmd_pose(Some(bad), &mut last), p1);
        assert_eq!(last, p1);
    }

    // Recovery on a later tick: a fresh valid pose is accepted and becomes the new hold.
    let p2 = Affine3A::from_translation(Vec3::new(-0.4, 1.72, -0.15));
    assert_eq!(resolve_hmd_pose(Some(p2), &mut last), p2);
    assert_eq!(last, p2);
    assert_eq!(resolve_hmd_pose(None, &mut last), p2);
}

#[test]
fn resolve_hmd_pose_rejects_singular_mirrored_overflow_and_degenerate_basis() {
    let mut last = Affine3A::IDENTITY;
    let valid_start =
        Affine3A::from_mat3_translation(Mat3::from_rotation_y(0.25), Vec3::new(0.1, 1.6, -0.2));
    assert_eq!(resolve_hmd_pose(Some(valid_start), &mut last), valid_start);
    assert_eq!(last, valid_start);

    let invalid_poses = [
        // Singular: zero basis matrix.
        Affine3A::from_mat3(Mat3::ZERO),
        // Singular: zero-length column.
        Affine3A::from_mat3(Mat3::from_diagonal(Vec3::new(1.0, 0.0, 1.0))),
        // Singular: collinear columns => det == 0.
        Affine3A::from_mat3(Mat3::from_cols(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(2.0, 4.0, 6.0),
            Vec3::new(0.0, 1.0, 0.0),
        )),
        // Mirrored: left-handed reflection with det < 0.
        Affine3A::from_mat3(Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0))),
        // Overflowed finite basis: y_axis.length_squared() and det become INFINITY.
        Affine3A::from_mat3(Mat3::from_diagonal(Vec3::new(1e20, 1e20, 1e20))),
        // Degenerate y_axis with length_squared() <= 1e-6.
        Affine3A::from_mat3(Mat3::from_diagonal(Vec3::new(1.0, 1e-4, 1.0))),
    ];
    assert!(
        invalid_poses.len() >= 6,
        "all rejection categories must fire"
    );

    for (idx, bad) in invalid_poses.into_iter().enumerate() {
        let held = resolve_hmd_pose(Some(bad), &mut last);
        assert_eq!(
            held, valid_start,
            "case {idx}: rejected pose must hold last valid pose"
        );
        assert_eq!(
            last, valid_start,
            "case {idx}: rejected pose must not overwrite last valid pose"
        );
        assert_eq!(
            resolve_hmd_pose(None, &mut last),
            valid_start,
            "case {idx}: subsequent None must still hold last valid pose"
        );
    }

    // Recovery: a valid rotated + translated rigid pose is accepted after rejects.
    let valid_recover = Affine3A::from_mat3_translation(
        Mat3::from_rotation_x(-0.4).mul_mat3(&Mat3::from_rotation_z(0.6)),
        Vec3::new(-0.35, 1.74, 0.12),
    );
    assert_eq!(
        resolve_hmd_pose(Some(valid_recover), &mut last),
        valid_recover
    );
    assert_eq!(last, valid_recover);

    // Another reject after recovery holds the new baseline, then recovers again.
    let mirrored_after_recovery =
        Affine3A::from_mat3(Mat3::from_diagonal(Vec3::new(1.0, 1.0, -1.0)));
    assert_eq!(
        resolve_hmd_pose(Some(mirrored_after_recovery), &mut last),
        valid_recover
    );
    assert_eq!(last, valid_recover);
    assert_eq!(resolve_hmd_pose(Some(valid_start), &mut last), valid_start);
    assert_eq!(last, valid_start);
}

#[test]
fn sanitize_battery_sample_skips_failed_or_non_finite_reads() {
    assert_eq!(sanitize_battery_sample(true, true, 0.75), Some(0.75));
    assert_eq!(sanitize_battery_sample(true, true, 1.5), Some(1.0));
    assert_eq!(sanitize_battery_sample(true, true, -0.2), Some(0.0));
    assert_eq!(sanitize_battery_sample(true, true, 0.0), Some(0.0));
    assert_eq!(sanitize_battery_sample(true, true, 1.0), Some(1.0));

    // Failed property reads must yield None, never a bogus 0% sample.
    assert_eq!(sanitize_battery_sample(true, false, 0.0), None);
    assert_eq!(sanitize_battery_sample(false, true, 0.8), None);
    assert_eq!(sanitize_battery_sample(false, false, 0.5), None);

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(sanitize_battery_sample(true, true, bad), None);
    }
}
