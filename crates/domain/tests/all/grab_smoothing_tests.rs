use domain::state::grab::{begin_grab, step_grab};
use domain::{AppConfig, ConfigError, ControllerSample, InputConfig, OverlayId};
use glam::{Affine3A, Quat, Vec3};

const DT: f32 = 1.0 / 90.0;
const OV: Vec3 = Vec3::new(0.0, 0.0, -1.5);
fn cfg(s: f32) -> InputConfig {
    InputConfig {
        grab_smoothing: s,
        ..InputConfig::default()
    }
}
fn rt(pos: Vec3, rot: Quat) -> Affine3A {
    Affine3A::from_rotation_translation(rot, pos)
}
fn ctrl(pos: Vec3, rot: Quat) -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: rt(pos, rot),
        ..Default::default()
    }
}
fn assert_close(a: Affine3A, b: Affine3A, tol: f32) {
    for (i, (x, y)) in a.to_cols_array().iter().zip(b.to_cols_array()).enumerate() {
        assert!((x - y).abs() <= tol, "col[{i}]: {x} vs {y}");
    }
}
fn angle_of(p: Affine3A) -> f32 {
    let q = Quat::from_affine3(&p);
    assert!(p.is_finite() && q.is_finite());
    2.0 * q.w.abs().clamp(0.0, 1.0).acos()
}

#[test]
fn grab_smoothing_default_and_validation_bounds() {
    assert_eq!(InputConfig::default().grab_smoothing, 0.65);
    for ok in [0.0_f32, 0.35, 0.65, 0.95] {
        let mut c = AppConfig::default();
        c.input.grab_smoothing = ok;
        assert_eq!(c.validate(), Ok(()), "{ok}");
    }
    for bad in [-0.01_f32, 0.96, f32::NAN, f32::INFINITY] {
        let mut c = AppConfig::default();
        c.input.grab_smoothing = bad;
        assert!(matches!(c.validate(), Err(ConfigError::OutOfRange { .. })));
    }
}
#[test]
fn grab_smoothing_zero_matches_target_pose_immediately() {
    let c = cfg(0.0);
    let start = rt(Vec3::ZERO, Quat::from_rotation_y(0.2));
    let overlay = rt(Vec3::new(0.1, 0.2, -1.5), Quat::from_rotation_x(-0.15));
    let mut anchor = begin_grab(start, overlay, OverlayId::Desktop(0), &c);
    let moved_rot = Quat::from_rotation_y(0.2) * Quat::from_rotation_z(0.1);
    let moved = rt(Vec3::new(0.35, -0.2, 0.15), moved_rot);
    let sample = ControllerSample {
        valid: true,
        pose: moved,
        ..Default::default()
    };
    let got = step_grab(&mut anchor, &sample, DT, &c);
    assert_close(got, moved * (start.inverse() * overlay), 1e-5);
}
#[test]
fn grab_smoothing_first_tick_is_partial_then_monotonically_converges() {
    let c = cfg(0.65);
    let overlay = Affine3A::from_translation(OV);
    let start = ctrl(Vec3::ZERO, Quat::IDENTITY);
    let mut anchor = begin_grab(start.pose, overlay, OverlayId::Desktop(0), &c);
    let sample = ctrl(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY);
    let target = OV + Vec3::X;
    let first = step_grab(&mut anchor, &sample, DT, &c);
    let ratio = (first.translation.x - overlay.translation.x) / target.x;
    assert!((ratio - 0.35).abs() < 0.03, "ratio={ratio}");
    assert!(ratio > 0.0 && ratio < 1.0);
    let mut prev = (Vec3::from(first.translation) - target).length();
    for tick in 1..30 {
        let p = step_grab(&mut anchor, &sample, DT, &c);
        let dist = (Vec3::from(p.translation) - target).length();
        assert!(dist.is_finite(), "tick {tick} non-finite");
        if prev > 1e-4 {
            assert!(dist < prev, "tick {tick}: {dist} >= {prev}");
        }
        prev = dist;
    }
    assert!(prev < 1e-3, "converged={prev}");
}
#[test]
fn grab_smoothing_attenuates_90hz_jitter() {
    let overlay = Affine3A::from_translation(OV);
    let base = ctrl(Vec3::ZERO, Quat::IDENTITY).pose;
    let p2p = |c: &InputConfig| -> f32 {
        let mut a = begin_grab(base, overlay, OverlayId::Desktop(0), c);
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..80 {
            let s = if i % 2 == 0 { 0.05 } else { -0.05 };
            let p = step_grab(&mut a, &ctrl(Vec3::new(s, 0.0, 0.0), Quat::IDENTITY), DT, c);
            if i >= 40 {
                lo = lo.min(p.translation.x);
                hi = hi.max(p.translation.x);
            }
        }
        assert!(lo.is_finite() && hi.is_finite());
        hi - lo
    };
    let exact = p2p(&cfg(0.0));
    let smooth = p2p(&cfg(0.65));
    assert!((exact - 0.10).abs() < 0.01, "exact={exact}");
    assert!(smooth < exact * 0.5, "smooth={smooth} exact={exact}");
    assert!(smooth > 0.002, "smooth={smooth}");
}
#[test]
fn grab_rotation_smooths_and_handles_antipodal_quaternion_sign() {
    let c = cfg(0.65);
    let overlay = Affine3A::from_translation(OV);
    let start = ctrl(Vec3::ZERO, Quat::IDENTITY).pose;
    let mut a = begin_grab(start, overlay, OverlayId::Desktop(0), &c);
    let target = std::f32::consts::FRAC_PI_2;
    let sample = ctrl(Vec3::ZERO, Quat::from_rotation_y(target));
    let first = angle_of(step_grab(&mut a, &sample, DT, &c));
    assert!((first - 0.35 * target).abs() < 0.08, "first={first}");
    let mut prev = first;
    for tick in 1..=60 {
        let angle = angle_of(step_grab(&mut a, &sample, DT, &c));
        assert!(angle >= prev - 1e-4, "tick {tick}: {angle} < {prev}");
        prev = angle;
    }
    assert!((prev - target).abs() < 5e-3, "prev={prev}");

    let mut a = begin_grab(start, overlay, OverlayId::Desktop(0), &c);
    a.local_rot = -a.local_rot;
    let small = 30.0_f32.to_radians();
    let sample = ctrl(Vec3::ZERO, Quat::from_rotation_y(small));
    let pose = step_grab(&mut a, &sample, DT, &c);
    let angle = angle_of(pose);
    assert!((angle - 0.35 * small).abs() < 0.08, "antipodal={angle}");
    let rx = pose.transform_vector3(Vec3::X);
    assert!(rx.z < -0.01, "long-way flip: {rx:?}");
}
#[test]
fn grab_smoothing_non_finite_inputs_never_produce_nan_or_panic() {
    let c = cfg(0.65);
    let overlay = Affine3A::from_translation(OV);
    let start = ctrl(Vec3::ZERO, Quat::IDENTITY).pose;
    let moved = ctrl(Vec3::new(0.4, -0.2, 0.1), Quat::from_rotation_z(0.5));
    for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut a = begin_grab(start, overlay, OverlayId::Desktop(0), &c);
        assert!(step_grab(&mut a, &moved, dt, &c).is_finite(), "dt={dt}");
        assert!(step_grab(&mut a, &moved, DT, &c).is_finite());
    }
    for s in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let sc = cfg(s);
        let mut a = begin_grab(start, overlay, OverlayId::Desktop(0), &sc);
        for _ in 0..5 {
            assert!(step_grab(&mut a, &moved, DT, &sc).is_finite(), "s={s}");
        }
    }
}
