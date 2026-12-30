use std::f32::consts::TAU;

use crate::common::bar_sim::{
    assert_affine_close, bar_sample, monitor_switch_button_uv, setup_no_wrist,
};
use crate::common::radial_sim::{aim_plane_px, has_attach, open_radial, three_monitors};
use crate::common::{frame, ray_missing_all};
use domain::math::ray_intersect_plane;
use domain::{
    AppCommand, BAR4_MONITOR_BUTTON_PX, DESKTOP_BAR_ASPECT_RATIO, DESKTOP_BAR_TEX_HEIGHT,
    DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, InteractionMode, MAX_RAY_LENGTH,
    RADIAL_ANGLE_HYSTERESIS_RAD, RADIAL_DEADZONE_HYSTERESIS_PX, RADIAL_Z_OFFSET_M,
    radial_overlay_pose, radial_select_sector,
};
use glam::{Affine3A, Vec2, Vec3};

fn bar_uv_from_px(px: f32, py: f32) -> Vec2 {
    Vec2::new(
        px / DESKTOP_BAR_TEX_WIDTH as f32,
        py / DESKTOP_BAR_TEX_HEIGHT as f32,
    )
}

fn px_to_local_m(px: f32, py: f32) -> Vec2 {
    let w = DESKTOP_BAR_WIDTH_METERS;
    let h = w / DESKTOP_BAR_ASPECT_RATIO;
    Vec2::new(
        (px / DESKTOP_BAR_TEX_WIDTH as f32 - 0.5) * w,
        (0.5 - py / DESKTOP_BAR_TEX_HEIGHT as f32) * h,
    )
}

#[test]
fn ray_intersect_plane_normalization_boundaries_and_guards() {
    let plane = Affine3A::from_translation(Vec3::new(0.2, -0.1, -1.0));
    let origin = Vec3::new(0.45, 0.15, 0.5);
    let (dist, local, world, normal) =
        ray_intersect_plane(origin, Vec3::new(0.0, 0.0, -5.0), plane).expect("scaled dir hit");
    assert!((dist - 1.5).abs() < 1e-5);
    assert!((local - Vec2::new(0.25, 0.25)).length() < 1e-5);
    assert!((world - Vec3::new(0.45, 0.15, -1.0)).length() < 1e-5);
    assert!((normal - Vec3::Z).length() < 1e-5);

    let at_max = Vec3::new(0.0, 0.0, MAX_RAY_LENGTH);
    assert!(ray_intersect_plane(at_max, Vec3::NEG_Z, Affine3A::IDENTITY).is_some());
    let past_max = Vec3::new(0.0, 0.0, MAX_RAY_LENGTH + 0.01);
    assert!(ray_intersect_plane(past_max, Vec3::NEG_Z, Affine3A::IDENTITY).is_none());
    assert!(ray_intersect_plane(Vec3::ZERO, Vec3::NEG_Z, Affine3A::IDENTITY).is_none());
    assert!(
        ray_intersect_plane(
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, -1e-7),
            Affine3A::IDENTITY
        )
        .is_none()
    );
    assert!(
        ray_intersect_plane(
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, -1e-5),
            Affine3A::IDENTITY
        )
        .is_some()
    );
    assert!(ray_intersect_plane(Vec3::new(0.0, 0.0, 1.0), Vec3::Z, Affine3A::IDENTITY).is_none());
    assert!(ray_intersect_plane(Vec3::new(f32::NAN, 0.0, 1.0), Vec3::NEG_Z, plane).is_none());
    assert!(ray_intersect_plane(origin, Vec3::new(0.0, f32::INFINITY, -1.0), plane).is_none());
    assert!(ray_intersect_plane(origin, Vec3::new(0.0, 0.0, -1e-7), plane).is_none());
    let singular = Affine3A::from_scale(Vec3::new(1.0, 1.0, 0.0));
    assert!(ray_intersect_plane(origin, Vec3::NEG_Z, singular).is_none());
    let non_finite_xf = Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    assert!(ray_intersect_plane(origin, Vec3::NEG_Z, non_finite_xf).is_none());
}

#[test]
fn radial_math_exact_boundaries_hysteresis_and_pose_clamp() {
    let dz = 56.0_f32;
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -dz), 4, dz, None),
        Some(0)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -(dz - 0.1)), 4, dz, None),
        None
    );
    let stay_r = dz - RADIAL_DEADZONE_HYSTERESIS_PX;
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -stay_r), 4, dz, Some(0)),
        Some(0)
    );
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -(stay_r - 0.1)), 4, dz, Some(0)),
        None
    );
    // Out-of-range prev_selected == count must not be kept.
    assert_eq!(
        radial_select_sector(Vec2::new(0.0, -100.0), 4, dz, Some(4)),
        Some(0)
    );
    // Nonzero prev sector hysteresis on both sides + wraparound seam on sector 3.
    let span = TAU / 4.0;
    let delta = RADIAL_ANGLE_HYSTERESIS_RAD * 0.5;
    for (prev, ang) in [
        (1, 1.0 * span + span * 0.5 + delta),
        (1, 1.0 * span - span * 0.5 - delta),
        (3, 3.0 * span + span * 0.5 + delta),
    ] {
        let off = Vec2::new(ang.sin(), -ang.cos()) * 100.0;
        assert_eq!(
            radial_select_sector(off, 4, dz, Some(prev)),
            Some(prev),
            "prev={prev} ang={ang}"
        );
    }
    let half_w = DESKTOP_BAR_WIDTH_METERS * 0.5;
    let half_h = half_w / DESKTOP_BAR_ASPECT_RATIO;
    let base = Affine3A::from_translation(Vec3::new(0.3, -0.2, -1.1));
    let clamped_hi = radial_overlay_pose(base, Vec2::new(10.0, 10.0));
    assert_affine_close(
        clamped_hi,
        base * Affine3A::from_translation(Vec3::new(half_w, half_h, RADIAL_Z_OFFSET_M)),
        1e-5,
    );
    let clamped_lo = radial_overlay_pose(base, Vec2::new(-10.0, -10.0));
    assert_affine_close(
        clamped_lo,
        base * Affine3A::from_translation(Vec3::new(-half_w, -half_h, RADIAL_Z_OFFSET_M)),
        1e-5,
    );
}

#[test]
fn radial_anchor_xy_clamping_fallback_and_laser_hit_point() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    let base = state.window(0).unwrap().bar_pose;
    let (bx, by, bw, bh) = BAR4_MONITOR_BUTTON_PX;
    let mut t = 0_u64;
    for (px, py, exp_px, exp_py) in [
        (240.0_f32, 20.0_f32, 240.0_f32, 20.0_f32),
        (308.0_f32, 76.0_f32, 308.0_f32, 76.0_f32),
    ] {
        let uv = bar_uv_from_px(px, py);
        t += 11;
        state.tick(&frame(t, bar_sample(&state, 0, uv, 0.0)), &cfg, &mut cmds);
        t += 11;
        state.tick(&frame(t, bar_sample(&state, 0, uv, 0.9)), &cfg, &mut cmds);
        t += cfg.input.radial_hold_ms;
        state.tick(&frame(t, bar_sample(&state, 0, uv, 0.9)), &cfg, &mut cmds);
        let expected_local = px_to_local_m(exp_px, exp_py);
        let expected_pose = radial_overlay_pose(base, expected_local);
        let InteractionMode::MonitorRadial {
            radial_open: true,
            radial_pose,
            ..
        } = state.mode
        else {
            panic!("expected open radial");
        };
        assert_affine_close(radial_pose, expected_pose, 1e-4);
        let hold_aim = aim_plane_px(radial_pose, Vec2::new(80.0, 0.0), 0.9);
        t += 11;
        state.tick(&frame(t, hold_aim), &cfg, &mut cmds);
        let vis = cmds
            .iter()
            .find_map(|c| match c {
                AppCommand::UpdateLaser { visual: v, .. } => Some(*v),
                _ => None,
            })
            .expect("laser update while radial open");
        let px_to_m = DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_TEX_WIDTH as f32;
        let expected_hit = radial_pose.transform_point3(Vec3::new(80.0 * px_to_m, 0.0, 0.0));
        assert!(vis.visible && vis.hit_distance > 0.0);
        assert!((vis.hit_point.unwrap() - expected_hit).length() < 1e-3);
        t += 11;
        state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    }
    // Aiming far away on hold tick falls back to button center anchor.
    t += 11;
    let mon_uv = monitor_switch_button_uv();
    state.tick(
        &frame(t, bar_sample(&state, 0, mon_uv, 0.9)),
        &cfg,
        &mut cmds,
    );
    t += cfg.input.radial_hold_ms;
    let mut away_hold = ray_missing_all();
    away_hold.pose = Affine3A::from_rotation_y(std::f32::consts::PI)
        * Affine3A::from_translation(Vec3::new(0.0, 0.0, 1.0));
    away_hold.trigger_value = 0.9;
    state.tick(&frame(t, away_hold), &cfg, &mut cmds);
    let center_pose = radial_overlay_pose(
        base,
        px_to_local_m(bx as f32 + bw as f32 * 0.5, by as f32 + bh as f32 * 0.5),
    );
    if let InteractionMode::MonitorRadial { radial_pose, .. } = state.mode {
        assert_affine_close(radial_pose, center_pose, 1e-4);
    } else {
        panic!("expected radial open with fallback center");
    }
}

#[test]
fn short_press_expanded_margin_all_four_edges() {
    let (cfg, mut state, mut cmds) = setup_no_wrist(three_monitors());
    let mut t = 0_u64;
    let mon_uv = monitor_switch_button_uv();
    let cases = [
        (220.0, 48.0, true),  // inside left (234 - 16 = 218)
        (214.0, 48.0, false), // outside left
        (328.0, 48.0, true),  // inside right (314 + 16 = 330)
        (334.0, 48.0, false), // outside right
        (274.0, 1.0, true),   // inside top
        (274.0, 98.0, true),  // inside bottom (84 + 16 = 100)
        (274.0, 104.0, false),
    ];
    for (px, py, should_switch) in cases {
        let before = state.window(0).unwrap().monitor_idx;
        t += 11;
        state.tick(
            &frame(t, bar_sample(&state, 0, mon_uv, 0.9)),
            &cfg,
            &mut cmds,
        );
        t += 11;
        state.tick(
            &frame(t, bar_sample(&state, 0, bar_uv_from_px(px, py), 0.0)),
            &cfg,
            &mut cmds,
        );
        let expected = if should_switch {
            (before + 1) % 3
        } else {
            before
        };
        assert_eq!(
            state.window(0).unwrap().monitor_idx,
            expected,
            "({px},{py})"
        );
        assert_eq!(has_attach(&cmds, (before + 1) % 3), should_switch);
    }
    // Sanity helper usage for open_radial laser check while held closed.
    let (_base, _rp, _) = open_radial(&mut state, &cfg, &mut cmds, &mut t);
}
