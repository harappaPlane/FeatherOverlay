use domain::{DEFAULT_OVERLAY_DISTANCE, MAX_RAY_LENGTH, math};
use glam::{Affine3A, Mat3, Quat, Vec3};

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn ray_intersect_front_oblique_and_exact_uv_bounds() {
    let overlay = Affine3A::IDENTITY;
    let (w, h) = (2.0, 1.0);

    let hit = math::ray_intersect_overlay(Vec3::new(0.0, 0.0, 1.5), Vec3::NEG_Z, overlay, w, h)
        .expect("center hit");
    assert!(approx_eq(hit.distance, 1.5, 1e-5));
    assert!(approx_eq(hit.uv.x, 0.5, 1e-5));
    assert!(approx_eq(hit.uv.y, 0.5, 1e-5));
    assert!(hit.world_point.abs_diff_eq(Vec3::ZERO, 1e-5));

    let hit = math::ray_intersect_overlay(
        Vec3::new(-1.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, -1.0),
        overlay,
        w,
        h,
    )
    .expect("oblique hit");
    assert!(approx_eq(hit.uv.x, 0.5, 1e-5));
    assert!(approx_eq(hit.distance, std::f32::consts::SQRT_2, 1e-5));

    let tl = math::ray_intersect_overlay(Vec3::new(-1.0, 0.5, 1.0), Vec3::NEG_Z, overlay, w, h)
        .expect("top-left exact boundary");
    assert!(approx_eq(tl.uv.x, 0.0, 1e-6));
    assert!(approx_eq(tl.uv.y, 0.0, 1e-6));

    let br = math::ray_intersect_overlay(Vec3::new(1.0, -0.5, 1.0), Vec3::NEG_Z, overlay, w, h)
        .expect("bottom-right exact boundary");
    assert!(approx_eq(br.uv.x, 1.0, 1e-6));
    assert!(approx_eq(br.uv.y, 1.0, 1e-6));

    assert!(
        math::ray_intersect_overlay(Vec3::new(-1.001, 0.0, 1.0), Vec3::NEG_Z, overlay, w, h)
            .is_none()
    );
    assert!(
        math::ray_intersect_overlay(Vec3::new(0.0, 0.501, 1.0), Vec3::NEG_Z, overlay, w, h)
            .is_none()
    );
}

#[test]
fn ray_intersect_rejects_back_parallel_and_invalid_inputs() {
    let overlay = Affine3A::IDENTITY;
    assert!(math::ray_intersect_overlay(Vec3::Z, Vec3::Z, overlay, 1.0, 1.0).is_none());
    assert!(math::ray_intersect_overlay(Vec3::ZERO, Vec3::NEG_Z, overlay, 1.0, 1.0).is_none());
    assert!(math::ray_intersect_overlay(Vec3::Z, Vec3::X, overlay, 1.0, 1.0).is_none());
    assert!(math::ray_intersect_overlay(Vec3::Z, Vec3::ZERO, overlay, 1.0, 1.0).is_none());
    assert!(math::ray_intersect_overlay(Vec3::Z, Vec3::NEG_Z, overlay, 0.0, 1.0).is_none());
    assert!(math::ray_intersect_overlay(Vec3::Z, Vec3::NEG_Z, overlay, 1.0, -0.5).is_none());
    assert!(math::ray_intersect_overlay(Vec3::NAN, Vec3::NEG_Z, overlay, 1.0, 1.0).is_none());
    assert!(
        math::ray_intersect_overlay(Vec3::Z, Vec3::NEG_Z, overlay, f32::INFINITY, 1.0).is_none()
    );
    let singular = Affine3A::from_mat3_translation(Mat3::ZERO, Vec3::ZERO);
    assert!(math::ray_intersect_overlay(Vec3::Z, Vec3::NEG_Z, singular, 1.0, 1.0).is_none());
}

#[test]
fn diagonal_size_billboard_rigidity_and_poses() {
    let (w, h) = math::size_from_diagonal(1.38, 1920, 1080).expect("16:9");
    assert!(approx_eq((w * w + h * h).sqrt(), 1.38, 1e-4));
    assert!(approx_eq(w / h, 16.0 / 9.0, 1e-4));
    let (wp, hp) = math::size_from_diagonal(1.0, 1080, 1920).expect("portrait");
    assert!(wp < hp);
    assert!(math::size_from_diagonal(0.0, 1920, 1080).is_none());
    assert!(math::size_from_diagonal(-1.0, 1920, 1080).is_none());
    assert!(math::size_from_diagonal(f32::NAN, 1920, 1080).is_none());
    assert!(math::size_from_diagonal(1.38, 0, 1080).is_none());

    assert_eq!(math::laser_uv_v_max(-1.0), 0.0);
    assert_eq!(math::laser_uv_v_max(0.0), 0.0);
    assert_eq!(math::laser_uv_v_max(f32::NAN), 0.0);
    assert!(approx_eq(
        math::laser_uv_v_max(2.0),
        2.0 / MAX_RAY_LENGTH,
        1e-6
    ));
    assert_eq!(math::laser_uv_v_max(MAX_RAY_LENGTH + 5.0), 1.0);

    for hmd_pos in [Vec3::new(0.0, 1.6, 0.0), Vec3::new(0.0, 0.0, 1.0)] {
        let pose = math::laser_billboard_pose(Vec3::ZERO, Vec3::NEG_Z, hmd_pos);
        let m = pose.matrix3;
        assert!(approx_eq(m.x_axis.length(), 1.0, 1e-5));
        assert!(approx_eq(m.y_axis.length(), 1.0, 1e-5));
        assert!(approx_eq(m.z_axis.length(), 1.0, 1e-5));
        assert!(approx_eq(m.determinant(), 1.0, 1e-5));
    }
    assert!(!math::compute_laser_visual(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y, None).visible);

    let hmd_pos = Vec3::new(1.0, 1.7, 2.0);
    let pitched = Affine3A::from_rotation_translation(Quat::from_rotation_x(0.7), hmd_pos);
    let front = math::hmd_front_pose(pitched, DEFAULT_OVERLAY_DISTANCE);
    assert!(approx_eq(
        front.translation.y,
        1.7 + DEFAULT_OVERLAY_DISTANCE * 0.7_f32.sin(),
        1e-4
    ));
    let front_pos = Vec3::from(front.translation);
    assert!(approx_eq(
        (front_pos - hmd_pos).length(),
        DEFAULT_OVERLAY_DISTANCE,
        1e-4
    ));
    assert!(approx_eq(
        Vec3::from(front.matrix3.z_axis).dot((hmd_pos - front_pos).normalize()),
        1.0,
        1e-4
    ));

    let down = Affine3A::from_rotation_translation(Quat::from_rotation_x(-0.7), hmd_pos);
    let clamped = math::hmd_front_pose(down, DEFAULT_OVERLAY_DISTANCE);
    assert!(approx_eq(clamped.translation.y, 1.7, 1e-5));
    assert!(approx_eq(
        (Vec3::from(clamped.translation) - hmd_pos).length(),
        DEFAULT_OVERLAY_DISTANCE,
        1e-4
    ));
    assert!(approx_eq(
        -math::hmd_front_pose(Affine3A::IDENTITY, 0.01).translation.z,
        0.2,
        1e-5
    ));

    let kb = math::keyboard_relative_pose(Affine3A::IDENTITY, 0.8, 25.0);
    assert!(approx_eq(kb.translation.y, -0.64, 1e-5));
    assert!(approx_eq(kb.translation.z, 0.06, 1e-5));
    assert!(kb.transform_vector3(Vec3::Z).y > 0.3);
}
