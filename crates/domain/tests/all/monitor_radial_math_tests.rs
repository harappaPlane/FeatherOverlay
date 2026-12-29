use std::f32::consts::{PI, TAU};

use domain::math::ray_intersect_plane;
use domain::{
    MAX_MONITORS, RADIAL_ANGLE_HYSTERESIS_RAD, RADIAL_CENTER_PX, RADIAL_DEADZONE_DEFAULT_PX,
    RADIAL_DEADZONE_HYSTERESIS_PX, RADIAL_DIRTY_RECT_PX, RADIAL_OUTER_RADIUS_PX,
    RADIAL_SHORT_PRESS_MARGIN_PX, RADIAL_Z_OFFSET_M, radial_overlay_pose, radial_sector_angles,
    radial_select_sector,
};
use glam::{Affine3A, Quat, Vec2, Vec3};

fn offset_at_angle(angle_cw_from_12: f32, radius: f32) -> Vec2 {
    Vec2::new(
        angle_cw_from_12.sin() * radius,
        -angle_cw_from_12.cos() * radius,
    )
}

#[test]
fn radial_constants_and_sector_angles_match_spec() {
    assert_eq!(RADIAL_CENTER_PX, (320.0, 240.0));
    assert!((RADIAL_OUTER_RADIUS_PX - 176.0).abs() < 1e-6);
    assert_eq!(RADIAL_DEADZONE_DEFAULT_PX, 56);
    assert!((RADIAL_DEADZONE_HYSTERESIS_PX - 8.0).abs() < 1e-6);
    assert!((RADIAL_ANGLE_HYSTERESIS_RAD - 0.087_266_46).abs() < 1e-6);
    assert!((RADIAL_Z_OFFSET_M - 0.015).abs() < 1e-6);
    assert!((RADIAL_SHORT_PRESS_MARGIN_PX - 16.0).abs() < 1e-6);
    assert_eq!(RADIAL_DIRTY_RECT_PX, (140, 60, 360, 360));

    assert_eq!(radial_sector_angles(0, 0), None);
    assert_eq!(radial_sector_angles(0, 1), None);
    assert_eq!(radial_sector_angles(2, 2), None);

    for count in [2_usize, 3, 4, MAX_MONITORS] {
        let span = TAU / count as f32;
        let mut total_span = 0.0_f32;
        for idx in 0..count {
            let (start, end, mid) = radial_sector_angles(idx, count).expect("sector angle");
            assert!((end - start - span).abs() < 1e-4, "count={count} idx={idx}");
            assert!(((start + end) * 0.5 - mid).abs() < 1e-4);
            if idx == 0 {
                // Sector 0 is centered at 12 o'clock (0 rad).
                assert!((mid.rem_euclid(TAU)).min(TAU - mid.rem_euclid(TAU)) < 1e-4);
            }
            total_span += end - start;
        }
        assert!((total_span - TAU).abs() < 1e-4);
    }
}

#[test]
fn radial_select_sector_clockwise_mapping_and_invalid_guards() {
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -100.0), 0, 56.0, None),
        None
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -100.0), 1, 56.0, None),
        None
    );

    for bad_off in [
        Vec2::new(f32::NAN, -100.0),
        Vec2::new(0.0, f32::INFINITY),
        Vec2::new(f32::NEG_INFINITY, 0.0),
    ] {
        assert_eq!(radial_select_sector(bad_off, 4, 56.0, Some(0)), None);
    }
    for bad_dz in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            radial_select_sector(Vec2::new(0.0, -100.0), 4, bad_dz, None),
            None
        );
    }

    // 4 monitors: 12 o'clock=0, 3=1, 6=2, 9=3.
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -100.0), 4, 56.0, None),
        Some(0)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(100.0, 0.0), 4, 56.0, None),
        Some(1)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, 100.0), 4, 56.0, None),
        Some(2)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(-100.0, 0.0), 4, 56.0, None),
        Some(3)
    );

    // Up to MAX_MONITORS = 8 sectors clockwise from 12 o'clock.
    for idx in 0..MAX_MONITORS {
        let (_, _, mid) = radial_sector_angles(idx, MAX_MONITORS).unwrap();
        let off = offset_at_angle(mid, 120.0);
        assert_eq!(
            radial_select_sector(off, MAX_MONITORS, 56.0, None),
            Some(idx),
            "8-monitor sector {idx}"
        );
    }
}

#[test]
fn radial_deadzone_clamping_and_hysteresis_suppress_jitter() {
    // Deadzone clamped to [20.0, 120.0].
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -15.0), 2, 1.0, None),
        None
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -25.0), 2, 1.0, None),
        Some(0)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -110.0), 2, 999.0, None),
        None
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -125.0), 2, 999.0, None),
        Some(0)
    );

    // Radial deadzone hysteresis (8 px).
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -52.0), 4, 56.0, None),
        None
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -52.0), 4, 56.0, Some(0)),
        Some(0)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -45.0), 4, 56.0, Some(0)),
        None
    );

    // Angular hysteresis at boundary between sector 0 and sector 1 (PI/4 for 4 monitors).
    let boundary = PI * 0.25;
    let slightly_past = offset_at_angle(boundary + RADIAL_ANGLE_HYSTERESIS_RAD * 0.4, 120.0);
    let clearly_past = offset_at_angle(boundary + RADIAL_ANGLE_HYSTERESIS_RAD * 1.5, 120.0);
    assert_eq!(
        radial_select_sector(slightly_past, 4, 56.0, Some(0)),
        Some(0)
    );
    assert_eq!(
        radial_select_sector(clearly_past, 4, 56.0, Some(0)),
        Some(1)
    );

    // Wraparound hysteresis between sector 3 and sector 0 (-PI/4).
    let wrap_boundary = -PI * 0.25;
    let wrap_small = offset_at_angle(wrap_boundary - RADIAL_ANGLE_HYSTERESIS_RAD * 0.4, 120.0);
    let wrap_large = offset_at_angle(wrap_boundary - RADIAL_ANGLE_HYSTERESIS_RAD * 1.5, 120.0);
    assert_eq!(radial_select_sector(wrap_small, 4, 56.0, Some(0)), Some(0));
    assert_eq!(radial_select_sector(wrap_large, 4, 56.0, Some(0)), Some(3));
}

#[test]
fn radial_overlay_pose_and_unclamped_ray_intersect_plane() {
    let rot = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-0.2);
    let bar_pose = Affine3A::from_rotation_translation(rot, Vec3::new(0.3, 1.2, -1.5));
    let anchor = Vec2::new(-0.04, 0.02);
    let radial = radial_overlay_pose(bar_pose, anchor);
    let expected = bar_pose.transform_point3(Vec3::new(anchor.x, anchor.y, RADIAL_Z_OFFSET_M));
    assert!((Vec3::from(radial.translation) - expected).length() < 1e-5);
    assert!((radial.matrix3.x_axis - bar_pose.matrix3.x_axis).length() < 1e-5);
    assert!((radial.matrix3.y_axis - bar_pose.matrix3.y_axis).length() < 1e-5);
    assert!((radial.matrix3.z_axis - bar_pose.matrix3.z_axis).length() < 1e-5);

    // Unclamped ray-plane hit far outside overlay bounds.
    let far_local = Vec2::new(2.5, -1.8);
    let origin = radial.transform_point3(Vec3::new(far_local.x, far_local.y, 1.25));
    let dir = radial.transform_vector3(-Vec3::Z).normalize();
    let (dist, local_xy, world_pt, world_n) =
        ray_intersect_plane(origin, dir, radial).expect("plane hit");
    assert!((dist - 1.25).abs() < 1e-4);
    assert!((local_xy - far_local).length() < 1e-4);
    let exp_world = radial.transform_point3(Vec3::new(far_local.x, far_local.y, 0.0));
    assert!((world_pt - exp_world).length() < 1e-4);
    let exp_n = radial.transform_vector3(Vec3::Z).normalize();
    assert!((world_n - exp_n).length() < 1e-4);

    // Parallel, behind-plane, zero-dir, non-finite, and singular cases yield None.
    let parallel_dir = radial.transform_vector3(Vec3::X).normalize();
    assert!(ray_intersect_plane(origin, parallel_dir, radial).is_none());
    assert!(ray_intersect_plane(origin, -dir, radial).is_none());
    assert!(ray_intersect_plane(origin, Vec3::ZERO, radial).is_none());
    assert!(ray_intersect_plane(Vec3::splat(f32::NAN), dir, radial).is_none());
    assert!(ray_intersect_plane(origin, dir, Affine3A::ZERO).is_none());
}
