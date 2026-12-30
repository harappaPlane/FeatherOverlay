use crate::common;
#[rustfmt::skip]
mod grab_hmd_roll {
use super::common::{aim_at_keyboard_key, single_monitor};
use domain::math::{facing_hmd_rotation, facing_hmd_rotation_with_up, hmd_up_vector, keyboard_relative_pose_for_aspect};
use domain::{AppConfig, AppState, CommandBuffer, ControllerSample, DesktopWindowState, FrameInput, InteractionMode, KeyboardLayout, KeyboardLayoutKind, OverlayId, desktop_bar_relative_pose, new_command_buffer};
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3};
const DT: f32 = 1.0 / 90.0;
const MS: u64 = 11;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
fn ctrl(pose: Affine3A) -> ControllerSample { ControllerSample { valid: true, pose, ..Default::default() } }
fn hmd(pos: Vec3) -> Affine3A { Affine3A::from_translation(pos) }
fn rot_pose(q: Quat, pos: Vec3) -> Affine3A { Affine3A::from_rotation_translation(q, pos) }
fn frame(now_ms: u64, hmd_pose: Affine3A, right: ControllerSample) -> FrameInput { FrameInput { now_ms, dt_secs: DT, hmd_pose, right, ..Default::default() } }
fn cfg() -> AppConfig { let mut c = AppConfig::default(); c.wrist.enabled = false; c.input.pointer_smoothing = 0.0; c.input.grab_smoothing = 0.0; c }
fn rot(pose: Affine3A) -> Quat { Quat::from_affine3(&pose).normalize() }
fn ang(a: Quat, b: Quat) -> f32 { 2.0 * a.normalize().dot(b.normalize()).abs().clamp(0.0, 1.0).acos() }
fn unit(q: Quat) -> bool { q.is_finite() && (q.length() - 1.0).abs() < 1e-4 }
fn faces(q: Quat, pos: Vec3, hpos: Vec3, min_dot: f32) -> bool { (q * Vec3::Z).dot((hpos - pos).normalize()) > min_dot }
fn vclose(a: Vec3, b: Vec3, tol: f32) -> bool { (a - b).length() <= tol }
fn proj_up(up: Vec3, pos: Vec3, hpos: Vec3) -> Vec3 { let z = (hpos - pos).normalize(); (up - z * up.dot(z)).normalize() }
fn close(a: Affine3A, b: Affine3A, tol: f32) { for (i, (x, y)) in a.to_cols_array().iter().zip(b.to_cols_array()).enumerate() { assert!((x - y).abs() <= tol, "col[{i}]: {x} vs {y}"); } }
fn grabbing(state: &AppState, target: OverlayId) -> bool { matches!(state.mode, InteractionMode::Grabbing { target: t, .. } if t == target) }
fn grab_parts(state: &AppState) -> (Vec3, f32) {
    match state.mode { InteractionMode::Grabbing { local_dir, current_dist, .. } => (local_dir, current_dist), _ => panic!("not grabbing") }
}
struct H { cfg: AppConfig, st: AppState, cmds: CommandBuffer, hp: Vec3, t: u64 }
impl H {
    fn new(cfg: AppConfig, hp: Vec3) -> Self {
        let mut st = AppState::new(cfg, single_monitor()); let mut cmds = new_command_buffer();
        st.add_window(hmd(hp), &mut cmds).expect("window 0"); st.tick(&frame(0, hmd(hp), ControllerSample::default()), &cfg, &mut cmds);
        Self { cfg, st, cmds, hp, t: MS }
    }
    fn tick_hmd(&mut self, pose: Affine3A, right: ControllerSample, n: usize) { for _ in 0..n { self.t += MS; self.st.tick(&frame(self.t, pose, right), &self.cfg, &mut self.cmds); } }
    fn tick(&mut self, right: ControllerSample, n: usize) { self.tick_hmd(hmd(self.hp), right, n); }
    fn show_keyboard(&mut self) {
        let show = ControllerSample { valid: true, toggle_keyboard: true, ..Default::default() };
        self.tick(show, 1); self.tick(ControllerSample::default(), 1); assert!(self.st.keyboard_visible);
    }
    fn win(&self) -> DesktopWindowState { *self.st.window(0).expect("window 0") }
    fn expected_kb(&self, w: DesktopWindowState) -> Affine3A { let spec = KeyboardLayout::for_preset(self.cfg.keyboard.layout, self.cfg.keyboard.size).spec(); keyboard_relative_pose_for_aspect(w.pose, w.size.1, spec.effective_width_meters(self.cfg.keyboard.width_meters), spec.aspect_ratio(), self.cfg.keyboard.tilt_degrees) }
    fn aim(&self) -> ControllerSample {
        let p = self.win().pose; let (_, r, _) = p.to_scale_rotation_translation();
        ctrl(Affine3A::from_rotation_translation(r, p.transform_point3(Vec3::Z)))
    }
    fn start_hmd(&mut self, hmd_pose: Affine3A) {
        let mut c = self.aim(); c.grab_pressed = true; self.tick_hmd(hmd_pose, c, 1);
        assert!(grabbing(&self.st, OverlayId::Desktop(0)));
    }
    fn ctrl_to(&self, pos: Vec3) -> ControllerSample { let (dir, dist) = grab_parts(&self.st); let mut c = ctrl(Affine3A::from_translation(pos - dir * dist)); c.grab_pressed = true; c }
    fn settle_hmd(&mut self, pose: Affine3A, pos: Vec3, n: usize) { let c = self.ctrl_to(pos); self.tick_hmd(pose, c, n); }
}
#[test]
fn hmd_up_vector_roll_back_scale_and_fallbacks() {
    assert_eq!(hmd_up_vector(hmd(Vec3::new(1.0, 2.0, 3.0))), Vec3::Y);
    let right = rot_pose(Quat::from_rotation_z(-HALF_PI), Vec3::ZERO); let left = rot_pose(Quat::from_rotation_z(HALF_PI), Vec3::ZERO);
    assert!(vclose(hmd_up_vector(right), Vec3::X, 1e-6) && vclose(hmd_up_vector(left), Vec3::NEG_X, 1e-6));
    let back = rot_pose(Quat::from_rotation_x(HALF_PI), Vec3::new(0.0, 1.6, 0.0)); assert!(vclose(hmd_up_vector(back), Vec3::Z, 1e-6));
    let scaled = Mat3::from_cols(Vec3::X * 2.0, Vec3::new(0.0, 3.0, 4.0), Vec3::Z * 0.5);
    assert!(vclose(hmd_up_vector(Affine3A::from_mat3_translation(scaled, Vec3::ONE)), Vec3::new(0.0, 0.6, 0.8), 1e-6));
    let bads = [Affine3A::from_mat3_translation(Mat3::ZERO, Vec3::new(0.0, 1.6, 0.0)), Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::X, Vec3::X, Vec3::Z), Vec3::ZERO), Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::NAN, Vec3::Y, Vec3::Z), Vec3::ZERO), Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::X, Vec3::Y, Vec3::INFINITY), Vec3::ZERO)];
    for bad in bads { assert_eq!(hmd_up_vector(bad), Vec3::Y, "{bad:?}"); }
}
#[test]
fn facing_with_up_tracks_side_and_back_without_pole_fallback() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let p = hp + Vec3::new(0.0, 0.0, -1.4);
    for (roll, expected_up) in [(Quat::from_rotation_z(-HALF_PI), Vec3::X), (Quat::from_rotation_z(HALF_PI), Vec3::NEG_X)] {
        let hmd_up = hmd_up_vector(rot_pose(roll, hp)); assert!(vclose(hmd_up, expected_up, 1e-6));
        let q = facing_hmd_rotation_with_up(p, hp, hmd_up, Quat::IDENTITY);
        assert!(unit(q) && faces(q, p, hp, 0.9999) && vclose(q * Vec3::Y, expected_up, 1e-4) && vclose(q * Vec3::X, hmd_up.cross(Vec3::Z), 1e-4));
        assert!((Mat3::from_quat(q).determinant() - 1.0).abs() < 1e-4, "side roll {expected_up:?}");
    }
    let back = rot_pose(Quat::from_rotation_x(HALF_PI), Vec3::ZERO); let back_up = hmd_up_vector(back); assert!(vclose(back_up, Vec3::Z, 1e-6));
    let overhead = Vec3::new(0.0, 3.0, 0.0); let fallback = Quat::from_rotation_y(0.4);
    let q = facing_hmd_rotation_with_up(overhead, Vec3::ZERO, back_up, fallback);
    assert!(unit(q) && faces(q, overhead, Vec3::ZERO, 0.9999) && vclose(q * Vec3::Y, Vec3::Z, 1e-4) && ang(q, fallback) > 1.0, "back fallback");
}
#[test]
fn facing_with_up_pole_fallback_invalid_hint_and_y_equivalence() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let fb = Quat::from_rotation_y(0.7);
    for ov in [Vec3::new(-1.4, 0.0, 0.0), Vec3::new(1.4, 0.0, 0.0)] { let q = facing_hmd_rotation_with_up(ov, Vec3::ZERO, Vec3::X, fb); assert!(unit(q) && ang(q, fb) < 1e-4, "parallel pole {ov:?}"); }
    let near = Vec3::new(1.0, 4.0_f32.to_radians().tan(), 0.0).normalize() * 1.4;
    let q = facing_hmd_rotation_with_up(near, Vec3::ZERO, Vec3::X, fb); assert!(unit(q) && ang(q, fb) < 1e-4, "within 4deg of pole");
    for bad_fb in [Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::from_xyzw(f32::NAN, 0.0, 0.0, 0.0)] { let q = facing_hmd_rotation_with_up(Vec3::new(1.4, 0.0, 0.0), Vec3::ZERO, Vec3::X, bad_fb); assert!(unit(q) && ang(q, Quat::IDENTITY) < 1e-4); }
    let p = hp + Vec3::new(0.8, 0.0, -1.1); let y_q = facing_hmd_rotation_with_up(p, hp, Vec3::Y, fb);
    assert!(ang(y_q, facing_hmd_rotation(p, hp, fb)) < 1e-5);
    for bad_up in [Vec3::ZERO, Vec3::NAN, Vec3::INFINITY] {
        let q = facing_hmd_rotation_with_up(p, hp, bad_up, fb); assert!(ang(q, y_q) < 1e-5, "bad up {bad_up:?}");
    }
    for (o, h) in [(hp, hp), (Vec3::NAN, hp), (p, Vec3::INFINITY), (p, p + Vec3::new(1e-4, 0.0, 0.0))] {
        let q = facing_hmd_rotation_with_up(o, h, Vec3::X, fb); assert!(unit(q) && ang(q, fb) < 1e-4, "bad pos {o:?} {h:?}");
    }
}
#[test]
fn lying_side_grab_tilts_window_bar_and_keyboard_then_freezes() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut h = H::new(cfg(), hp); h.show_keyboard();
    let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp); let up = hmd_up_vector(side); assert!(vclose(up, Vec3::X, 1e-6));
    h.start_hmd(side); let p = hp + Vec3::new(0.5, 0.0, -1.2); h.settle_hmd(side, p, 60);
    let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY); let expected = proj_up(up, p, hp); let w = h.win(); let r = rot(w.pose);
    assert!(ang(r, target) < 0.01 && vclose(r * Vec3::Y, expected, 0.02), "win {:?}", r * Vec3::Y);
    close(w.bar_pose, desktop_bar_relative_pose(w.pose, w.size.1), 1e-4); let bar_r = rot(w.bar_pose);
    assert!(vclose(bar_r * Vec3::Y, expected, 0.02), "bar {:?}", bar_r * Vec3::Y);
    close(h.st.keyboard_pose, h.expected_kb(w), 1e-4);
    let (wp, bp, kb) = (w.pose, w.bar_pose, h.st.keyboard_pose);
    let mut rel = h.ctrl_to(p); rel.grab_pressed = false; h.tick_hmd(hmd(hp), rel, 8);
    assert!(!grabbing(&h.st, OverlayId::Desktop(0)));
    close(h.win().pose, wp, 1e-5); close(h.win().bar_pose, bp, 1e-5); close(h.st.keyboard_pose, kb, 1e-5);
}
#[test]
fn lying_opposite_side_keyboard_grab_overrides_spawn_tilt_and_freezes() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut config = cfg(); config.keyboard.tilt_degrees = 30.0;
    let mut h = H::new(config, hp); h.show_keyboard(); let side = rot_pose(Quat::from_rotation_z(HALF_PI), hp);
    let up = hmd_up_vector(side); assert!(vclose(up, Vec3::NEG_X, 1e-6));
    let spawn = rot(h.st.keyboard_pose); assert!(((spawn * Vec3::Z).y - 30.0_f32.to_radians().sin()).abs() < 1e-3);
    let mut grab = aim_at_keyboard_key(&h.st, KeyboardLayoutKind::Jis, "a"); grab.grab_pressed = true;
    h.tick_hmd(side, grab, 1); assert!(grabbing(&h.st, OverlayId::Keyboard));
    let p = hp + Vec3::new(0.0, 0.0, -1.3); h.settle_hmd(side, p, 60);
    let r = rot(h.st.keyboard_pose); let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY);
    assert!((Vec3::from(h.st.keyboard_pose.translation) - p).length() < 1e-3 && ang(r, target) < 0.01 && vclose(r * Vec3::Y, up, 0.02), "kb {:?}", r * Vec3::Y);
    let frozen = h.st.keyboard_pose; let mut rel = h.ctrl_to(p); rel.grab_pressed = false;
    h.tick_hmd(hmd(hp), rel, 1); assert!(!grabbing(&h.st, OverlayId::Keyboard));
    h.tick_hmd(hmd(hp), rel, 8); close(h.st.keyboard_pose, frozen, 1e-5);
}
#[test]
fn lying_on_back_grab_overhead_aligns_up_without_pole_spin() {
    let hp = Vec3::ZERO; let mut h = H::new(cfg(), hp); let back = rot_pose(Quat::from_rotation_x(HALF_PI), hp);
    let up = hmd_up_vector(back); assert!(vclose(up, Vec3::Z, 1e-6)); h.start_hmd(back);
    let p = Vec3::new(0.0, 3.0, 0.0); let c = h.ctrl_to(p); let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY);
    let mut prev = rot(h.win().pose);
    for tick in 0..90 {
        h.tick_hmd(back, c, 1); let w = h.win(); assert!(w.pose.is_finite() && w.bar_pose.is_finite(), "tick {tick}");
        let r = rot(w.pose); assert!(ang(prev, r) < 0.5, "tick {tick} pole spin"); prev = r;
    }
    let w = h.win(); let r = rot(w.pose);
    assert!((Vec3::from(w.pose.translation) - p).length() < 1e-3 && ang(r, target) < 0.01 && faces(r, p, hp, 0.999), "back grab {:?}", r);
    assert!(vclose(r * Vec3::Y, Vec3::Z, 0.02), "up {:?}", r * Vec3::Y);
}
#[test]
fn continuous_hmd_roll_transitions_smoothly_without_snaps() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut h = H::new(cfg(), hp); let upright = hmd(hp); h.start_hmd(upright);
    let p = hp + Vec3::new(0.6, 0.0, -1.1); h.settle_hmd(upright, p, 60); let c = h.ctrl_to(p);
    let start_r = rot(h.win().pose); let mut prev = start_r;
    for i in 1..=90 {
        let a = HALF_PI * i as f32 / 90.0; let pose = rot_pose(Quat::from_rotation_z(-a), hp);
        h.tick_hmd(pose, c, 1); let w = h.win(); assert!(w.pose.is_finite() && w.bar_pose.is_finite(), "roll {i}");
        let r = rot(w.pose); assert!(ang(prev, r) < 0.25, "roll tick {i} snap"); prev = r;
    }
    let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp); h.settle_hmd(side, p, 60);
    let r = rot(h.win().pose); let target = facing_hmd_rotation_with_up(p, hp, Vec3::X, Quat::IDENTITY); let expected = proj_up(Vec3::X, p, hp);
    assert!(ang(start_r, target) > 1.0 && ang(r, target) < 0.01 && vclose(r * Vec3::Y, expected, 0.02), "final {:?}", r * Vec3::Y);
}
#[test]
fn singular_or_nan_hmd_rotation_stays_finite_and_recovers() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut h = H::new(cfg(), hp); h.show_keyboard();
    let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp); h.start_hmd(side);
    let p = hp + Vec3::new(0.4, 0.0, -1.2); h.settle_hmd(side, p, 60); let c = h.ctrl_to(p); let held = rot(h.win().pose);
    let bads = [Affine3A::from_mat3_translation(Mat3::ZERO, hp), Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::NAN, Vec3::Y, Vec3::Z), hp), Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::X, Vec3::Y, Vec3::INFINITY), hp),
        Affine3A::from_mat3_translation(Mat3::from_diagonal(Vec3::splat(1e20)), hp), Affine3A::from_mat3_translation(Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0)), hp)];
    for bad in bads { for _ in 0..2 { h.tick_hmd(bad, c, 1); let w = h.win();
        assert!(w.pose.is_finite() && w.bar_pose.is_finite() && h.st.keyboard_pose.is_finite(), "bad {bad:?}");
        assert!(ang(rot(w.pose), held) < 0.02, "bad {bad:?} rolled toward Y: {:?}", rot(w.pose) * Vec3::Y); } }
    h.tick_hmd(side, c, 1); assert!(h.win().pose.is_finite() && ang(rot(h.win().pose), held) < 0.02, "recovery tick jerked");
    h.settle_hmd(side, p, 60);
    let r = rot(h.win().pose); let target = facing_hmd_rotation_with_up(p, hp, Vec3::X, Quat::IDENTITY); let expected = proj_up(Vec3::X, p, hp);
    assert!(ang(r, target) < 0.01 && vclose(r * Vec3::Y, expected, 0.02), "recover {:?}", r * Vec3::Y);
}
#[test]
fn stick_depth_adjustment_works_while_lying_sideways() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut h = H::new(cfg(), hp); let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp);
    h.start_hmd(side); let p = hp + Vec3::new(0.4, 0.0, -1.2); h.settle_hmd(side, p, 60);
    let mut c = h.ctrl_to(p); c.stick = Vec2::new(0.0, 1.0);
    let (_, d0) = grab_parts(&h.st); let y0 = h.win().pose.translation.y; h.tick_hmd(side, c, 15);
    let (_, d1) = grab_parts(&h.st); let w = h.win();
    assert!(d1 > d0 + 0.1 && (w.pose.translation.y - y0).abs() < 1e-3, "depth {d0} -> {d1}");
    let r = rot(w.pose); let target = facing_hmd_rotation_with_up(Vec3::from(w.pose.translation), hp, Vec3::X, Quat::IDENTITY);
    assert!(ang(r, target) < 0.08 && (r * Vec3::Y).dot(target * Vec3::Y) > 0.995, "stick up {:?}", r * Vec3::Y);
}
}
