use crate::common;

use common::{aim_at_keyboard_key, frame, ray_aimed_at_desktop, ray_missing_all, single_monitor};
use domain::keyboard_layout::KEYBOARD_ASPECT_RATIO;
use domain::math::{self, ray_intersect_overlay};
use domain::state::pointer::PointerState;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, InputConfig, KeyboardLayoutKind,
    MAX_RAY_LENGTH, MonitorLayout, MonitorRect, new_command_buffer,
};
use glam::{Affine3A, Quat, Vec2, Vec3};

#[test]
fn monitor_layout_filters_degenerate_rects_and_initial_monitor_uses_primary() {
    let layout = MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: 500,
            top: 500,
            width: 0,
            height: 0,
            is_primary: false,
        },
        MonitorRect {
            left: -100,
            top: -100,
            width: -50,
            height: 100,
            is_primary: false,
        },
        MonitorRect {
            left: -1280,
            top: -200,
            width: 1280,
            height: 1024,
            is_primary: false,
        },
    ]);
    assert_eq!(layout.monitors.len(), 2);
    assert!(layout.monitors.iter().all(|m| m.width > 0 && m.height > 0));
    assert_eq!((layout.virtual_x, layout.virtual_y), (-1280, -200));
    assert_eq!((layout.virtual_width, layout.virtual_height), (3200, 1280));

    let layout = MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: false,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 1080,
            height: 1920,
            is_primary: true,
        },
    ]);
    assert_eq!(layout.primary_index(), 1);
    let mut cfg = AppConfig::default();
    cfg.display.initial_monitor = 99;
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    let wid = state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap();
    assert_eq!(state.window(wid).unwrap().monitor_idx, 0);
}

#[test]
fn ray_rejects_backface_and_beyond_max_length() {
    let overlay = Affine3A::IDENTITY;
    let back = ray_intersect_overlay(Vec3::new(0.0, 0.0, -1.0), Vec3::Z, overlay, 1.0, 1.0);
    assert!(back.is_none());
    let far_back = ray_intersect_overlay(
        Vec3::new(0.0, 0.0, -MAX_RAY_LENGTH),
        Vec3::Z,
        overlay,
        1.0,
        1.0,
    );
    assert!(far_back.is_none());
    let max_hit = ray_intersect_overlay(
        Vec3::new(0.0, 0.0, MAX_RAY_LENGTH),
        Vec3::NEG_Z,
        overlay,
        1.0,
        1.0,
    )
    .expect("exact MAX_RAY_LENGTH hit must still be accepted");
    assert!((max_hit.distance - MAX_RAY_LENGTH).abs() < 1e-5);
    let too_far = ray_intersect_overlay(
        Vec3::new(0.0, 0.0, MAX_RAY_LENGTH + 0.01),
        Vec3::NEG_Z,
        overlay,
        1.0,
        1.0,
    );
    assert!(too_far.is_none());
}

#[test]
fn hmd_front_pose_preserves_yaw_when_looking_straight_up_or_down() {
    let yaw = std::f32::consts::FRAC_PI_2;
    let expected_fwd = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    let origin = Vec3::new(0.4, 1.6, -0.3);
    let up_rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(yaw);
    let up = math::hmd_front_pose(Affine3A::from_rotation_translation(up_rot, origin), 1.5);
    assert!((Vec3::from(up.translation) - origin - Vec3::new(0.0, 1.5, 0.0)).length() < 1e-4);
    assert!((Vec3::from(up.matrix3.z_axis) - Vec3::NEG_Y).length() < 1e-4);
    assert!((Vec3::from(up.matrix3.y_axis) - up_rot * Vec3::Y).length() < 1e-4);
    assert!((up.matrix3.determinant() - 1.0).abs() < 1e-4);
    let down_rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-yaw);
    let down = math::hmd_front_pose(Affine3A::from_rotation_translation(down_rot, origin), 1.5);
    let delta = Vec3::from(down.translation) - origin;
    assert!(delta.y.abs() < 1e-5);
    assert!((delta.normalize() - expected_fwd).length() < 1e-4);
    let fwd = -Vec3::from(down.matrix3.z_axis);
    assert!(fwd.is_finite() && (fwd - expected_fwd).length() < 1e-4);
    assert!((down.matrix3.determinant() - 1.0).abs() < 1e-4);
}

#[test]
fn wide_keyboard_pose_drops_below_desktop() {
    let desktop =
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.3), Vec3::new(0.2, 1.5, -1.2));
    let (desktop_h, tilt) = (0.675, 25.0);
    let narrow = math::keyboard_relative_pose_for_width(desktop, desktop_h, 0.7, tilt);
    let wide = math::keyboard_relative_pose_for_width(desktop, desktop_h, 1.2, tilt);
    assert!(
        wide.translation.y < narrow.translation.y - 0.01,
        "wider keyboard must be placed further down"
    );
    let kb_h = 1.2 / KEYBOARD_ASPECT_RATIO;
    let top_local = desktop
        .inverse()
        .transform_point3(wide.transform_point3(Vec3::new(0.0, kb_h * 0.5, 0.0)));
    assert!(
        top_local.y < -desktop_h * 0.5,
        "keyboard top {} overlaps desktop bottom {}",
        top_local.y,
        -desktop_h * 0.5
    );
}

#[test]
fn pointer_scroll_saturates_and_non_desktop_hover_clears_accum() {
    let cfg = InputConfig::default();
    let mut out = new_command_buffer();
    let mut pointer = PointerState::default();
    pointer.step_scroll(f32::MAX, f32::MAX, &cfg, &mut out);
    let delta = out.iter().find_map(|c| match *c {
        AppCommand::MouseWheel { delta } => Some(delta),
        _ => None,
    });
    assert_eq!(delta, Some(i32::MAX));
    out.clear();
    pointer.step_scroll(-f32::MAX, f32::MAX, &cfg, &mut out);
    let delta = out.iter().find_map(|c| match *c {
        AppCommand::MouseWheel { delta } => Some(delta),
        _ => None,
    });
    assert_eq!(delta, Some(i32::MIN));

    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(0, toggle), &cfg, &mut cmds);
    state.tick(&frame(10, ControllerSample::default()), &cfg, &mut cmds);
    let mut hover = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    hover.right_click_mod = true;
    hover.stick = Vec2::new(0.0, 0.5);
    state.tick(&frame(20, hover), &cfg, &mut cmds);
    assert!(state.pointer.scroll_accum > 0.0);
    let kb = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    state.tick(&frame(30, kb), &cfg, &mut cmds);
    assert_eq!(state.pointer.scroll_accum, 0.0);
    state.tick(&frame(40, hover), &cfg, &mut cmds);
    assert!(state.pointer.scroll_accum > 0.0);
    state.tick(&frame(50, ray_missing_all()), &cfg, &mut cmds);
    assert_eq!(state.pointer.scroll_accum, 0.0);
}
