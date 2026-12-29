use crate::common::gaze_spawn_support::{
    DIST, EPS, affine_close, assert_basis_eq, assert_orthonormal, pose, qpose, vclose,
};
use domain::math;
use glam::{Affine3A, Mat3, Quat, Vec3};

#[test]
fn supine_straight_up_places_overlay_overhead_facing_down_for_all_yaws() {
    let pos = Vec3::new(0.25, 1.65, -0.15);
    for yaw in [0.0_f32, 37.0, -90.0, 180.0] {
        let q = qpose(90.0, yaw, 0.0);
        let hmd = pose(q, pos);
        let front = math::hmd_front_pose(hmd, DIST);
        assert!(vclose(Vec3::from(front.translation), pos + Vec3::Y * DIST));
        assert!(vclose(Vec3::from(front.matrix3.z_axis), Vec3::NEG_Y));
        assert!(vclose(Vec3::from(front.matrix3.y_axis), q * Vec3::Y));
        assert_basis_eq(front, hmd);
        assert_orthonormal(front);
    }
}

#[test]
fn reclined_upward_gaze_preserves_exact_3d_center_and_pitch_roll() {
    let pos = Vec3::new(-0.3, 1.55, 0.2);
    for (pitch, yaw, roll) in [(30.0_f32, 25.0_f32, 35.0_f32), (60.0, -40.0, -50.0)] {
        let q = qpose(pitch, yaw, roll);
        let hmd = pose(q, pos);
        let front = math::hmd_front_pose(hmd, DIST);
        let fwd = q * Vec3::NEG_Z;
        assert!(fwd.y > 0.0);
        assert!(vclose(Vec3::from(front.translation), pos + fwd * DIST));
        let expected_y = pos.y + DIST * pitch.to_radians().sin();
        assert!((front.translation.y - expected_y).abs() <= EPS);
        assert_basis_eq(front, hmd);
        assert!(vclose(Vec3::from(front.matrix3.z_axis), -fwd));
        assert_orthonormal(front);
    }
}

#[test]
fn side_lying_horizontal_gaze_keeps_horizontal_center_and_90_deg_roll() {
    let pos = Vec3::new(0.1, 1.7, 0.0);
    for roll in [90.0_f32, -90.0] {
        let q = qpose(0.0, 30.0, roll);
        let hmd = pose(q, pos);
        let front = math::hmd_front_pose(hmd, DIST);
        let fwd = q * Vec3::NEG_Z;
        assert!(vclose(Vec3::from(front.translation), pos + fwd * DIST));
        assert!((front.translation.y - pos.y).abs() <= EPS);
        assert_basis_eq(front, hmd);
        assert!(Vec3::from(front.matrix3.y_axis).y.abs() <= EPS);
        assert_orthonormal(front);
    }
}

#[test]
fn downward_gaze_clamps_to_horizontal_at_hmd_height_and_keeps_distance() {
    let pos = Vec3::new(0.4, 1.6, -0.3);
    let expected_fwd = Quat::from_rotation_y(35.0_f32.to_radians()) * Vec3::NEG_Z;
    for (pitch, roll) in [
        (-15.0_f32, 0.0_f32),
        (-45.0, 30.0),
        (-89.0, -20.0),
        (-90.0, 0.0),
    ] {
        let q = qpose(pitch, 35.0, roll);
        let hmd = pose(q, pos);
        let front = math::hmd_front_pose(hmd, DIST);
        let expected_pos = pos + expected_fwd * DIST;
        assert!(vclose(Vec3::from(front.translation), expected_pos));
        assert!((front.translation.y - pos.y).abs() <= EPS);
        assert!(((Vec3::from(front.translation) - pos).length() - DIST).abs() <= EPS);
        let front_fwd = -Vec3::from(front.matrix3.z_axis);
        assert!(front_fwd.y.abs() <= EPS && vclose(front_fwd, expected_fwd));
        let hmd_fwd = q * Vec3::NEG_Z;
        let lifted_up = Quat::from_rotation_arc(hmd_fwd, expected_fwd) * (q * Vec3::Y);
        let z_axis = -expected_fwd;
        let expected_x = lifted_up.cross(z_axis).normalize();
        let expected_y = z_axis.cross(expected_x).normalize();
        assert!(vclose(Vec3::from(front.matrix3.x_axis), expected_x));
        assert!(vclose(Vec3::from(front.matrix3.y_axis), expected_y));
        assert_orthonormal(front);
    }
}

#[test]
fn near_nadir_roll_pose_remains_finite_orthonormal_and_faces_hmd() {
    let pos = Vec3::new(0.0, 1.6, 0.0);
    for pitch in [-89.9_f32, -89.95, -89.999, -90.0] {
        let hmd = pose(qpose(pitch, 0.0, 90.0), pos);
        let front = math::hmd_front_pose(hmd, DIST);
        assert!(front.is_finite());
        assert_orthonormal(front);
        assert!((front.translation.y - pos.y).abs() <= EPS);
        assert!(((Vec3::from(front.translation) - pos).length() - DIST).abs() <= EPS);
        let to_hmd = (pos - Vec3::from(front.translation)).normalize();
        assert!(Vec3::from(front.matrix3.z_axis).dot(to_hmd) > 0.999);
    }
}

#[test]
fn side_lying_roll_continuity_across_zero_pitch() {
    let pos = Vec3::new(0.0, 1.6, 0.0);
    let up = math::hmd_front_pose(pose(qpose(2.0, 0.0, 90.0), pos), DIST);
    let down = math::hmd_front_pose(pose(qpose(-2.0, 0.0, 90.0), pos), DIST);
    for (a, b) in [
        (up.matrix3.x_axis, down.matrix3.x_axis),
        (up.matrix3.y_axis, down.matrix3.y_axis),
        (up.matrix3.z_axis, down.matrix3.z_axis),
    ] {
        let dot = a.dot(b);
        assert!(dot > 0.995, "roll jump across pitch 0: dot={dot}");
    }
}

#[test]
fn hmd_front_pose_defensive_fallbacks_clamping_and_scale_orthonormality() {
    let good_pos = Vec3::new(1.0, 2.0, 3.0);
    let q = qpose(20.0, 30.0, 0.0);
    let fwd = q * Vec3::NEG_Z;
    for bad_pos in [Vec3::NAN, Vec3::splat(f32::INFINITY)] {
        let hmd = pose(q, bad_pos);
        let front = math::hmd_front_pose(hmd, DIST);
        assert!(vclose(Vec3::from(front.translation), fwd * DIST));
        assert_basis_eq(front, hmd);
        assert_orthonormal(front);
    }
    let bad_matrices = [
        Mat3::from_cols(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::Y, Vec3::Z),
        Mat3::ZERO,
        Mat3::from_cols(Vec3::X, Vec3::X, Vec3::Z),
        Mat3::from_cols(-Vec3::X, Vec3::Y, Vec3::Z),
    ];
    let fallback = math::hmd_front_pose(Affine3A::from_translation(good_pos), DIST);
    for m in bad_matrices {
        let hmd = Affine3A::from_mat3_translation(m, good_pos);
        let front = math::hmd_front_pose(hmd, DIST);
        assert!(affine_close(front, fallback));
        assert!(vclose(
            Vec3::from(front.translation),
            good_pos - Vec3::Z * DIST
        ));
        assert_orthonormal(front);
    }
    for (scales, pitch, yaw, roll) in [
        (Vec3::splat(2.0), 30.0_f32, 40.0_f32, 15.0_f32),
        (Vec3::new(2.0, 0.5, 3.0), 30.0, 40.0, 15.0),
        (Vec3::new(2.0, 0.5, 3.0), -40.0, 20.0, 30.0),
    ] {
        let rot = qpose(pitch, yaw, roll);
        let r = Mat3::from_quat(rot);
        let m = Mat3::from_cols(
            r.x_axis * scales.x,
            r.y_axis * scales.y,
            r.z_axis * scales.z,
        );
        let hmd = Affine3A::from_mat3_translation(m, good_pos);
        let front = math::hmd_front_pose(hmd, DIST);
        assert_orthonormal(front);
        assert!(affine_close(
            front,
            math::hmd_front_pose(pose(rot, good_pos), DIST)
        ));
        if pitch < 0.0 {
            assert!((front.translation.y - good_pos.y).abs() <= EPS);
        } else {
            assert_basis_eq(front, pose(rot, Vec3::ZERO));
            assert!(vclose(
                Vec3::from(front.translation),
                good_pos + (rot * Vec3::NEG_Z) * DIST
            ));
        }
    }
    let hmd = Affine3A::from_translation(good_pos);
    for (dist, expected) in [
        (0.01_f32, 0.2_f32),
        (-3.0, 0.2),
        (0.2, 0.2),
        (f32::NAN, 1.5),
        (f32::INFINITY, 1.5),
        (f32::NEG_INFINITY, 1.5),
        (500.0, 100.0),
        (f32::MAX, 100.0),
    ] {
        let front = math::hmd_front_pose(hmd, dist);
        assert!(vclose(
            Vec3::from(front.translation),
            good_pos - Vec3::Z * expected
        ));
    }
    let overflow_pos = Vec3::splat(f32::MAX);
    let overflow = math::hmd_front_pose(pose(q, overflow_pos), DIST);
    assert!(overflow.is_finite());
    assert_orthonormal(overflow);
}
