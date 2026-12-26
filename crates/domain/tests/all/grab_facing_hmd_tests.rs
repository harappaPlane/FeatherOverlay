use crate::common;
#[rustfmt::skip]
mod grab_facing_hmd {
use super::common::{aim_at_keyboard_key, single_monitor};
use domain::math::{facing_hmd_rotation, facing_hmd_rotation_with_up, hmd_up_vector};
use domain::state::grab::{begin_grab, step_grab, step_grab_facing_hmd};
use domain::{AppConfig, AppState, CommandBuffer, ControllerSample, DesktopWindowState, FrameInput, InputConfig, InteractionMode, KeyboardLayoutKind, OverlayId, desktop_bar_relative_pose, new_command_buffer};
use glam::{Affine3A, EulerRot, Mat3, Quat, Vec2, Vec3};
const DT: f32 = 1.0 / 90.0;
const MS: u64 = 11;
fn ctrl(pose: Affine3A) -> ControllerSample { ControllerSample { valid: true, pose, ..Default::default() } }
fn grab_ctrl(pose: Affine3A) -> ControllerSample { ControllerSample { grab_pressed: true, ..ctrl(pose) } }
fn hmd(pos: Vec3) -> Affine3A { Affine3A::from_translation(pos) }
fn frame(now_ms: u64, hmd_pose: Affine3A, right: ControllerSample) -> FrameInput { FrameInput { now_ms, dt_secs: DT, hmd_pose, right, ..Default::default() } }
fn cfg(smoothing: f32) -> AppConfig { let mut c = AppConfig::default(); c.wrist.enabled = false; c.input.pointer_smoothing = 0.0; c.input.grab_smoothing = smoothing; c }
fn input_cfg(smoothing: f32) -> InputConfig { InputConfig { grab_smoothing: smoothing, ..InputConfig::default() } }
fn rot(pose: Affine3A) -> Quat { Quat::from_affine3(&pose).normalize() }
fn ang(a: Quat, b: Quat) -> f32 { 2.0 * a.normalize().dot(b.normalize()).abs().clamp(0.0, 1.0).acos() }
fn unit(q: Quat) -> bool { q.is_finite() && (q.length() - 1.0).abs() < 1e-4 }
fn faces(q: Quat, pos: Vec3, hpos: Vec3, min_dot: f32) -> bool { (q * Vec3::Z).dot((hpos - pos).normalize()) > min_dot }
fn up(q: Quat, roll_tol: f32) -> bool { (q * Vec3::X).y.abs() < roll_tol && (q * Vec3::Y).y > 0.0 }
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
    fn tick_hmd(&mut self, hp_pose: Affine3A, right: ControllerSample, n: usize) {
        for _ in 0..n { self.t += MS; self.st.tick(&frame(self.t, hp_pose, right), &self.cfg, &mut self.cmds); }
    }
    fn tick(&mut self, right: ControllerSample, n: usize) { self.tick_hmd(hmd(self.hp), right, n); }
    fn win(&self) -> DesktopWindowState { *self.st.window(0).expect("window 0") }
    fn aim(&self) -> ControllerSample {
        let p = self.win().pose; let (_, r, _) = p.to_scale_rotation_translation();
        ctrl(Affine3A::from_rotation_translation(r, p.transform_point3(Vec3::new(0.0, 0.0, 1.0))))
    }
    fn start(&mut self) {
        let mut c = self.aim(); c.grab_pressed = true; self.tick(c, 1);
        assert!(grabbing(&self.st, OverlayId::Desktop(0)));
    }
    fn ctrl_to(&self, pos: Vec3) -> ControllerSample {
        let (dir, dist) = grab_parts(&self.st); grab_ctrl(Affine3A::from_translation(pos - dir * dist))
    }
    fn settle(&mut self, pos: Vec3, n: usize) { let c = self.ctrl_to(pos); self.tick(c, n); }
    fn settle_hmd(&mut self, hp_pose: Affine3A, pos: Vec3, n: usize) { let c = self.ctrl_to(pos); self.tick_hmd(hp_pose, c, n); }
}
#[test]
fn facing_hmd_rotation_full_circle_and_poles_fallback() {
    let hp = Vec3::new(0.2, 1.6, -0.3); let fb = Quat::from_rotation_y(0.7);
    for i in 0..16 {
        let a = std::f32::consts::TAU * i as f32 / 16.0; let p = hp + Vec3::new(1.4 * a.sin(), 0.0, 1.4 * a.cos());
        let r = facing_hmd_rotation(p, hp, fb); assert!(unit(r) && faces(r, p, hp, 0.9999) && up(r, 1e-5), "angle {i}: {r:?}");
    }
    for dir in [Vec3::Y, -Vec3::Y, Vec3::new(0.02, 1.0, 0.03), Vec3::new(-0.03, -1.0, 0.01)] {
        let r = facing_hmd_rotation(hp + dir.normalize() * 1.4, hp, fb); assert!(unit(r) && ang(r, fb) < 1e-4, "pole {dir:?}");
    }
    for (o, h) in [(hp, hp), (Vec3::NAN, hp), (Vec3::INFINITY, hp), (hp, Vec3::NAN), (hp, Vec3::NEG_INFINITY)] {
        let r = facing_hmd_rotation(o, h, fb); assert!(unit(r) && ang(r, fb) < 1e-4);
    }
    for bad in [Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::from_xyzw(f32::NAN, 0.0, 0.0, 0.0), Quat::from_xyzw(f32::INFINITY, 0.0, 0.0, 0.0)] {
        let r = facing_hmd_rotation(hp, hp, bad); assert!(unit(r) && ang(r, Quat::IDENTITY) < 1e-4);
    }
}
#[test]
fn grabbed_desktop_faces_hmd_through_full_360_sweep() {
    let mut h = H::new(cfg(0.0), Vec3::new(0.0, 1.6, 0.0)); h.start();
    for i in 0..16 {
        let a = std::f32::consts::PI + std::f32::consts::TAU * i as f32 / 16.0; let p = h.hp + Vec3::new(1.35 * a.sin(), 0.0, 1.35 * a.cos());
        h.settle(p, 30); let w = h.win(); let r = rot(w.pose);
        assert!((Vec3::from(w.pose.translation) - p).length() < 1e-3 && faces(r, p, h.hp, 0.999) && up(r, 1e-3), "sweep {i}: {r:?}");
    }
}
#[test]
fn grab_follows_hmd_rotation_and_pitches_toward_hmd_height() {
    let mut h = H::new(cfg(0.0), Vec3::new(0.0, 1.6, 0.0)); h.start();
    let rot_hmd = Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, 0.7, -0.4, 0.8), h.hp); let up = hmd_up_vector(rot_hmd);
    let lvl = h.hp + Vec3::new(0.5, 0.0, -1.2); h.settle_hmd(rot_hmd, lvl, 60); let target = facing_hmd_rotation_with_up(lvl, h.hp, up, Quat::IDENTITY); let r = rot(h.win().pose);
    assert!(ang(r, target) < 0.01 && (r * Vec3::Y).dot(proj_up(up, lvl, h.hp)) > 0.999, "lvl roll mismatch: {r:?} vs {target:?}");
    for (dy, upward) in [(-0.6_f32, true), (0.6_f32, false)] {
        let p = h.hp + Vec3::new(0.4, dy, -1.2); h.settle_hmd(rot_hmd, p, 60); let r = rot(h.win().pose); let y = (r * Vec3::Z).y;
        let target = facing_hmd_rotation_with_up(p, h.hp, up, Quat::IDENTITY);
        assert!((if upward { y > 0.1 } else { y < -0.1 }) && ang(r, target) < 0.01 && (r * Vec3::Y).dot(proj_up(up, p, h.hp)) > 0.999, "pitch mismatch: {r:?}");
    }
}
#[test]
fn step_grab_facing_hmd_smooths_over_015s_for_all_grab_smoothing() {
    let hp3 = Vec3::new(0.2, 1.6, -0.3); let hp = hmd(hp3); let op = hp3 + Vec3::new(0.9, 0.0, -1.1);
    let initial = Quat::from_rotation_y(1.2); let overlay = Affine3A::from_rotation_translation(initial, op); let start = hmd(hp3);
    let target = facing_hmd_rotation(op, hp3, Quat::IDENTITY); let gap0 = ang(initial, target); assert!(gap0 > 0.8);
    for s in [0.0_f32, 0.65] {
        let ic = input_cfg(s); let mut a = begin_grab(start, overlay, OverlayId::Desktop(0), &ic); let c = ctrl(start);
        let mut p = step_grab_facing_hmd(&mut a, &c, hp, DT, &ic); let g1 = ang(rot(p), target);
        assert!(p.is_finite() && (Vec3::from(p.translation) - op).length() < 1e-3 && g1 < gap0 * 0.95 && g1 > gap0 * 0.3, "s={s} gap1={g1}");
        for _ in 0..13 { p = step_grab_facing_hmd(&mut a, &c, hp, DT, &ic); }
        assert!(ang(rot(p), target) < gap0 * 0.09, "s={s} gap15");
        for _ in 0..8 { p = step_grab_facing_hmd(&mut a, &c, hp, DT, &ic); }
        assert!(ang(rot(p), target) < gap0 * 0.03, "s={s} gap25");
    }
}
#[test]
fn step_grab_facing_hmd_matches_step_grab_motion_depth_and_non_finite() {
    let hp3 = Vec3::new(0.1, 1.6, 0.0); let hp = hmd(hp3); let op = hp3 + Vec3::new(0.5, 0.0, -1.5);
    let overlay = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.5), op);
    let start = hmd(hp3 + Vec3::new(0.0, 0.0, 0.3)); let c0 = ctrl(start);
    for s in [0.0_f32, 0.65] {
        let ic = input_cfg(s); let mut base = begin_grab(start, overlay, OverlayId::Desktop(0), &ic);
        let mut face = begin_grab(start, overlay, OverlayId::Desktop(0), &ic);
        let d0 = base.current_dist; let mut c = c0; c.stick = Vec2::new(0.0, 0.8);
        for i in 0..25 {
            if i < 15 { c.pose = hmd(hp3 + Vec3::new(0.1 * i as f32, 0.0, 0.02 * i as f32)); }
            let a = step_grab(&mut base, &c, DT, &ic); let b = step_grab_facing_hmd(&mut face, &c, hp, DT, &ic);
            assert!(b.is_finite() && (Vec3::from(a.translation) - Vec3::from(b.translation)).length() < 1e-4);
            assert!(i < 22 || faces(rot(b), Vec3::from(b.translation), hp3, 0.999));
        }
        assert!(face.current_dist > d0 + 0.2, "stick depth must increase");
    }
    let ic = InputConfig::default();
    let bads = [hmd(Vec3::NAN), hmd(Vec3::INFINITY), Affine3A::from_rotation_translation(Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0), hp3), Affine3A::from_mat3_translation(Mat3::ZERO, hp3)];
    for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for bad in bads {
            let mut a = begin_grab(start, overlay, OverlayId::Desktop(0), &ic);
            assert!(step_grab_facing_hmd(&mut a, &c0, bad, dt, &ic).is_finite());
            assert!(step_grab_facing_hmd(&mut a, &c0, hp, DT, &ic).is_finite());
        }
    }
}
#[test]
fn app_grab_start_smooths_then_release_freezes_desktop_bar_and_keyboard() {
    let mut h = H::new(cfg(0.0), Vec3::new(0.0, 1.6, 0.0));
    let show = ControllerSample { valid: true, toggle_keyboard: true, ..Default::default() };
    h.tick(show, 1); assert!(h.st.keyboard_visible); h.tick(ControllerSample::default(), 1);
    let p = h.hp + Vec3::new(0.8, 0.0, -1.1); let r0 = Quat::from_rotation_y(1.2); let angled = Affine3A::from_rotation_translation(r0, p);
    let w = h.st.window_mut(0).unwrap(); w.pose = angled; w.bar_pose = desktop_bar_relative_pose(angled, w.size.1);
    let target = facing_hmd_rotation(p, h.hp, Quat::IDENTITY); let gap0 = ang(r0, target);
    let mut c = h.aim(); c.grab_pressed = true; h.tick(c, 2);
    let g1 = ang(rot(h.win().pose), target); assert!(g1 < gap0 * 0.95 && g1 > gap0 * 0.3, "gap1={g1}");
    h.tick(c, 12); assert!(ang(rot(h.win().pose), target) < gap0 * 0.09, "gap15");
    let mut rel = h.ctrl_to(p); rel.grab_pressed = false; h.tick(rel, 1); assert!(!grabbing(&h.st, OverlayId::Desktop(0)));
    let (wp, bp, kb) = (h.win().pose, h.win().bar_pose, h.st.keyboard_pose);
    let far = Affine3A::from_rotation_translation(Quat::from_rotation_y(1.1), Vec3::new(2.5, 0.5, 1.8));
    h.tick_hmd(far, rel, 5); close(h.win().pose, wp, 1e-5); close(h.win().bar_pose, bp, 1e-5); close(h.st.keyboard_pose, kb, 1e-5);
}
#[test]
fn grabbed_window_holds_previous_rotation_inside_hmd_pole_cone() {
    let mut h = H::new(cfg(0.0), Vec3::new(0.0, 1.6, 0.0)); h.start(); h.settle(h.hp + Vec3::new(0.7, 0.0, -1.1), 60);
    let stable = rot(h.win().pose); assert!(((stable * Vec3::Z).y).abs() < 1e-3); let mut prev = stable;
    for p in [h.hp + Vec3::new(0.0, 0.9, 0.0), h.hp + Vec3::new(0.0, -0.9, 0.0)] {
        let c = h.ctrl_to(p);
        for _ in 0..8 {
            h.tick(c, 1); let pose = h.win().pose; let r = rot(pose);
            assert!(pose.is_finite() && ang(r, stable) < 0.05 && ang(r, prev) < 0.05, "pole drifted {r:?}"); prev = r;
        }
        assert!((Vec3::from(h.win().pose.translation) - p).length() < 1e-3);
    }
    let back = h.hp + Vec3::new(-0.8, 0.0, -1.0); h.settle(back, 30); assert!(faces(rot(h.win().pose), back, h.hp, 0.999));
}
#[test]
fn keyboard_spawn_tilt_ignored_when_grabbed_and_pose_freezes_after_release() {
    let mut cfg = cfg(0.0); cfg.keyboard.tilt_degrees = 30.0; let mut h = H::new(cfg, Vec3::new(0.0, 1.6, 0.0));
    let show = ControllerSample { valid: true, toggle_keyboard: true, ..Default::default() };
    h.tick(show, 1); assert!(h.st.keyboard_visible); h.tick(ControllerSample::default(), 1);
    let spawn = rot(h.st.keyboard_pose);
    assert!(((spawn * Vec3::Z).y - 30.0_f32.to_radians().sin()).abs() < 1e-3 && up(spawn, 1e-3), "spawn tilt");
    let mut grab = aim_at_keyboard_key(&h.st, KeyboardLayoutKind::Jis, "a"); grab.grab_pressed = true; h.tick(grab, 1);
    assert!(grabbing(&h.st, OverlayId::Keyboard));
    let p = h.hp + Vec3::new(0.0, 0.0, -1.3); let ctrl = h.ctrl_to(p); h.tick(ctrl, 30);
    let r = rot(h.st.keyboard_pose); let target = facing_hmd_rotation(p, h.hp, Quat::IDENTITY);
    assert!((Vec3::from(h.st.keyboard_pose.translation) - p).length() < 1e-3);
    assert!(ang(r, target) < 0.01 && ((r * Vec3::Z).y).abs() < 1e-3 && up(r, 1e-3), "tilt leaked: {r:?}");
    let mut rel = h.ctrl_to(p); rel.grab_pressed = false; h.tick(rel, 1); assert!(!grabbing(&h.st, OverlayId::Keyboard));
    let frozen = h.st.keyboard_pose; h.tick_hmd(hmd(h.hp + Vec3::new(2.0, -0.7, 1.5)), rel, 6); close(h.st.keyboard_pose, frozen, 1e-5);
}
#[test]
fn grab_facing_invariants_bar_lock_depth_and_app_non_finite() {
    let mut h = H::new(cfg(0.0), Vec3::new(0.0, 1.6, 0.0));
    h.st.window_mut(0).unwrap().locked = true; let mut c = h.aim(); c.grab_pressed = true;
    let before = h.win().pose; h.tick(c, 1); assert!(!grabbing(&h.st, OverlayId::Desktop(0))); close(h.win().pose, before, 1e-6);
    h.st.window_mut(0).unwrap().locked = false; h.tick(ControllerSample { valid: true, grab_pressed: false, ..Default::default() }, 1); h.start();
    let p = h.hp + Vec3::new(0.4, 0.0, -1.2); let mut c = h.ctrl_to(p); c.stick = Vec2::new(0.0, 1.0);
    let (_, d0) = grab_parts(&h.st); let y0 = h.win().pose.translation.y; h.tick(c, 15);
    assert!(grab_parts(&h.st).1 > d0 + 0.1 && (h.win().pose.translation.y - y0).abs() < 1e-3);
    let w = h.win(); assert!(w.pose.is_finite() && w.bar_pose.is_finite());
    close(w.bar_pose, desktop_bar_relative_pose(w.pose, w.size.1), 1e-5);
    let c = h.ctrl_to(p);
    let bads = [(f32::NAN, hmd(h.hp)), (DT, hmd(Vec3::NAN)), (f32::INFINITY, hmd(Vec3::INFINITY)), (f32::NEG_INFINITY, hmd(Vec3::NAN))];
    for (dt, bh) in bads {
        h.t += MS; let inp = FrameInput { now_ms: h.t, dt_secs: dt, hmd_pose: bh, right: c, ..Default::default() };
        h.st.tick(&inp, &h.cfg, &mut h.cmds);
        let w = h.win(); assert!(w.pose.is_finite() && w.bar_pose.is_finite() && h.st.keyboard_pose.is_finite());
    }
    h.tick(c, 1); assert!(h.win().pose.is_finite());
}
}
