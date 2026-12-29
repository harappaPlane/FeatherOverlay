#![allow(dead_code)]

use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, DEFAULT_OVERLAY_DISTANCE, FrameInput,
};
use glam::{Affine3A, Quat, Vec3};

pub const DIST: f32 = DEFAULT_OVERLAY_DISTANCE;
pub const EPS: f32 = 1e-4;

pub fn cfg() -> AppConfig {
    let mut c = AppConfig::default();
    c.wrist.enabled = false;
    c.input.pointer_smoothing = 0.0;
    c
}

pub fn qpose(pitch_deg: f32, yaw_deg: f32, roll_deg: f32) -> Quat {
    Quat::from_rotation_y(yaw_deg.to_radians())
        * Quat::from_rotation_x(pitch_deg.to_radians())
        * Quat::from_rotation_z(roll_deg.to_radians())
}

pub fn pose(q: Quat, pos: Vec3) -> Affine3A {
    Affine3A::from_rotation_translation(q, pos)
}

pub fn vclose(a: Vec3, b: Vec3) -> bool {
    (a - b).length() <= EPS
}

pub fn affine_close(a: Affine3A, b: Affine3A) -> bool {
    vclose(Vec3::from(a.translation), Vec3::from(b.translation))
        && vclose(Vec3::from(a.matrix3.x_axis), Vec3::from(b.matrix3.x_axis))
        && vclose(Vec3::from(a.matrix3.y_axis), Vec3::from(b.matrix3.y_axis))
        && vclose(Vec3::from(a.matrix3.z_axis), Vec3::from(b.matrix3.z_axis))
}

pub fn assert_orthonormal(p: Affine3A) {
    let x = Vec3::from(p.matrix3.x_axis);
    let y = Vec3::from(p.matrix3.y_axis);
    let z = Vec3::from(p.matrix3.z_axis);
    assert!(x.is_finite() && y.is_finite() && z.is_finite());
    for v in [x, y, z] {
        assert!(
            (v.length() - 1.0).abs() <= EPS,
            "axis length {}",
            v.length()
        );
    }
    assert!(x.dot(y).abs() <= EPS && y.dot(z).abs() <= EPS && x.dot(z).abs() <= EPS);
    assert!((p.matrix3.determinant() - 1.0).abs() <= EPS);
}

pub fn assert_basis_eq(a: Affine3A, b: Affine3A) {
    assert!(vclose(
        Vec3::from(a.matrix3.x_axis),
        Vec3::from(b.matrix3.x_axis)
    ));
    assert!(vclose(
        Vec3::from(a.matrix3.y_axis),
        Vec3::from(b.matrix3.y_axis)
    ));
    assert!(vclose(
        Vec3::from(a.matrix3.z_axis),
        Vec3::from(b.matrix3.z_axis)
    ));
}

pub fn tick(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t: &mut u64,
    hmd: Affine3A,
    right: ControllerSample,
) {
    let input = FrameInput {
        now_ms: *t,
        dt_secs: 1.0 / 90.0,
        hmd_pose: hmd,
        right,
        ..Default::default()
    };
    state.tick(&input, cfg, cmds);
    *t += 11;
}

pub fn pulse(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    t: &mut u64,
    hmd: Affine3A,
    mut right: ControllerSample,
) {
    tick(state, cfg, cmds, t, hmd, ControllerSample::default());
    right.valid = true;
    tick(state, cfg, cmds, t, hmd, right);
    tick(state, cfg, cmds, t, hmd, ControllerSample::default());
}
